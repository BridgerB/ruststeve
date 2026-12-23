//! The world as one value, changed only by folding what the server sent
//! (brain/ruststeve/design/world-value.md). `World::step` is the only way it changes: an event
//! in, effects out. No I/O, no clock: time and randomness arrive on `Event::Tick`.
//!
//! Every field says what it means and when it changes, as clojurecraft's `model.clj` did for its
//! world map.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::Arc;

use data::generated::dimensions::DIMENSION_TYPES;
use data::generated::movement::movement;
use data::generated::shapes::collision;
use data::types::Collision;
use data::{BlockKind, EntityKind, ItemKind};
use memory::{Memory, Seen};
use physics::boat::{self, Boat, Keys};
use physics::{Body, Controls, Fluid, FluidKind, Surface};
use protocol::chunk::Column;
use protocol::metadata::MetaValue;
use protocol::nbt::Death;
use protocol::packets::{
    INPUT_BACKWARD, INPUT_FORWARD, INPUT_JUMP, INPUT_LEFT, INPUT_RIGHT, INPUT_SHIFT, INPUT_SPRINT,
};
use protocol::slot::{Slot, Wear};
use protocol::{C2s, Out, PlayerCommandAction, S2c, Session};

pub mod biome;
pub mod stage;
pub mod time;
// >>> structures (84): structure markers seen as a column arrives (`observe_column_markers`).
mod structures;
// <<< structures (84)
pub use biome::{BIOME_REGISTRY, ticks};
pub use stage::Stage;

/// How long hits are kept: a minute of server ticks (a case file's "first hit in the last
/// minute", clojurecraft's observability rule).
pub const HITS_KEPT_TICKS: u64 = 1200;

/// A hit on the bot, from a `damage_event` naming its own entity.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Server ticks when it landed.
    pub at_tick: u64,
    /// The damage type's name (`mob_attack`, `lava`, `fall`), from the generated registry in
    /// the order the server syncs it; `unknown:<id>` for an id the table lacks.
    pub damage_type: String,
    /// The entity behind it and the one that dealt it (an arrow's shooter, the arrow), by kind
    /// when the world holds them; `None` for no entity or one the world does not hold.
    pub cause: Option<EntityKind>,
    pub direct: Option<EntityKind>,
}

/// An entity as the server last described it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Entity {
    pub kind: EntityKind,
    /// Feet position, in blocks.
    pub pos: [f64; 3],
    /// Metadata by index, as skimmed (brain/wire/wire-entity-metadata.md).
    pub metadata: BTreeMap<u8, MetaValue>,
    /// Server ticks when it was added and last moved or described.
    pub first_seen: u64,
    pub last_seen: u64,
    /// The server said it died (entity event 3); it is removed a moment later.
    #[serde(default)]
    pub dead: bool,
    /// The bot has sent it an `attack`: its death counts as a kill.
    #[serde(default)]
    pub struck: bool,
    /// Its UUID, from `add_entity` (truth files name mobs by it).
    #[serde(default)]
    pub uuid: Option<[u8; 16]>,
    /// Its velocity as the server last set it, blocks per tick (a fireball's heading).
    #[serde(default)]
    pub velocity: Option<[f64; 3]>,
    /// The newest entity-event statuses with their server tick (`ENTITY_STATUSES_KEPT`).
    #[serde(default)]
    pub statuses: Vec<(u64, i8)>,
    /// The newest damage events on it: tick, damage type, and whether the bot dealt it
    /// (`ENTITY_HURTS_KEPT`). A real server sends no hurt animation for a mob, so this is how
    /// a swing is known to have landed (clojurecraft hear.clj).
    #[serde(default)]
    pub hurts: Vec<Hurt>,
    /// Where its head points, degrees (`rotate_head`): an enderman facing the bot.
    #[serde(default)]
    pub head_yaw: Option<f32>,
    /// Its body's yaw, degrees, from the moves that carry one (issue 20g: the perched dragon's
    /// facing, `plan::dragon`). `None` until one comes.
    #[serde(default)]
    pub yaw: Option<f32>,
    /// What it holds and wears, by equipment slot (0 main hand, 1 off hand, 2 to 5 feet to
    /// head, 6 body, 7 saddle): a wither skeleton's sword, a piglin's crossbow.
    #[serde(default)]
    pub equipment: BTreeMap<u8, ItemKind>,
    /// Its last main-hand swing (`animate` 0), server tick: a strike coming.
    #[serde(default)]
    pub swung_at: Option<u64>,
    /// A fireball's acceleration power (`projectile_power`).
    #[serde(default)]
    pub power: Option<f64>,
    /// Its velocity at spawn, from `add_entity` (issue 19b: a thrown eye's first motion). Kept
    /// apart from `velocity` (the server's later `set_entity_motion`), which the fireball
    /// readers take as "sent since".
    #[serde(default)]
    pub spawn_velocity: Option<[f64; 3]>,
    /// What rides it (`set_passengers`).
    #[serde(default)]
    pub passengers: Vec<i32>,
    /// Effects on it by name, with their amplifier.
    #[serde(default)]
    pub effects: BTreeMap<String, i32>,
    /// Its attributes as the server sent them (base plus add-value modifiers).
    #[serde(default)]
    pub attributes: BTreeMap<String, f64>,
    /// Its velocity as seen, blocks a server tick (issue 76, the bow's lead): the move over the
    /// position samples (moves and syncs) of its last few `update_interval`s, over the ticks
    /// they span (`Entity::sample_move`). `None` until two samples, and after a teleport or a
    /// jump (the history starts again). `Entity::seen_vel_now` is what to lead on.
    #[serde(default)]
    pub seen_vel: Option<[f64; 3]>,
    /// The world's tick (`World::ticks`) `seen_vel` was taken at: its age.
    #[serde(default)]
    pub seen_vel_at: Option<u64>,
    /// The last position sample: the world's tick and the feet.
    #[serde(default)]
    pub seen_from: Option<(u64, [f64; 3])>,
    /// The position samples of the last few intervals, oldest first (`sample_move`).
    #[serde(default)]
    pub seen_track: Vec<(u64, [f64; 3])>,
    // >>> food (78)
    /// A fishing bobber's angler, hooked entity and bite (`S2c::AddFishingHook`, then its
    /// metadata); `None` for anything else.
    #[serde(default)]
    pub bobber: Option<Bobber>,
    /// An animal in love: the server tick its love runs out (entity event 18, the hearts
    /// `Animal.setInLove` broadcasts, plus `LOVE_TICKS`); `None` until one comes. The server
    /// also sends 18 for a parent just after a birth (`Animal.spawnChildFromBreeding`, after
    /// `resetLove`): a pair that has just bred reads in love too, while on its cooldown. The
    /// hearts themselves are the client's own particles (`Animal.handleEntityEvent`): no
    /// particle packet comes (probe 46204458717).
    #[serde(default)]
    pub in_love_until: Option<u64>,
    // <<< food (78)
}

/// A seen velocity over this many blocks a tick is a jump, not a move (a mob's fall ends at
/// 3.92: `LivingEntity.travel`'s 0.08 gravity with 0.98 drag); it is dropped.
pub const SEEN_VEL_MAX: f64 = 4.0;
/// With no move for this many `update_interval`s the entity stood still: the server sends no
/// move for a position that did not change (`ServerEntity.sendChanges`).
pub const SEEN_VEL_STALE_INTERVALS: u64 = 2;
/// The velocity is taken over the samples of this many intervals (9 ticks for most mobs:
/// three moves, so a tick of jitter is a ninth, and a turn shows within half a second).
pub const SEEN_VEL_WINDOW_INTERVALS: u64 = 3;
/// The move cadence for a kind the generated table does not hold (`EntityType.Builder`'s
/// default `updateInterval`).
pub const DEFAULT_UPDATE_INTERVAL: u64 = 3;

/// The server ticks between two moves of `kind` (`EntityType.updateInterval`).
pub fn update_interval(kind: EntityKind) -> u64 {
    data::generated::mobs::mob(kind).map_or(DEFAULT_UPDATE_INTERVAL, |m| {
        u64::from(m.update_interval.max(1))
    })
}

// >>> food (78)
/// A fishing bobber as the server describes it (issue 78).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bobber {
    /// The angler's entity id, from the bobber's `add_entity` data; `None` when the data is the
    /// bobber's own id, which the server sends for a hook with no owner
    /// (`FishingHook.getAddEntityPacket`, probe 46204458717).
    pub owner: Option<i32>,
    /// The entity on the hook (`FishingHook.DATA_HOOKED_ENTITY`, sent as id + 1, 0 for none).
    pub hooked: Option<i32>,
    /// A fish is on (`FishingHook.DATA_BITING`): a use now reels in a catch.
    pub biting: bool,
}

/// A bobber's hooked-entity data index (`FishingHook.DATA_HOOKED_ENTITY`, an int): the first
/// after `Entity`'s eight (0 flags to 7 frozen ticks), `Projectile` defining none (probe
/// 46204458717: `javap` of the three classes' static initialisers, the 26.1.2 jar).
pub const BOBBER_HOOKED: u8 = 8;
/// A bobber's bite data index (`FishingHook.DATA_BITING`, a boolean).
pub const BOBBER_BITING: u8 = 9;
/// An animal's love time from the hearts on (`Animal.setInLove`: `inLove = 600`).
pub const LOVE_TICKS: u64 = 600;
/// The entity event an animal's love broadcasts (`Animal.setInLove`, hearts in
/// `Animal.handleEntityEvent`).
pub const EVENT_LOVE: i8 = 18;

impl Bobber {
    /// Read its hooked entity and bite from its metadata.
    fn read(&mut self, metadata: &BTreeMap<u8, MetaValue>) {
        if let Some(MetaValue::Int(v)) = metadata.get(&BOBBER_HOOKED) {
            self.hooked = (*v > 0).then(|| v - 1);
        }
        if let Some(MetaValue::Bool(b)) = metadata.get(&BOBBER_BITING) {
            self.biting = *b;
        }
    }
}

/// A creature by the game's own category (cows, sheep, pigs, chickens): the kinds whose
/// entity event 18 is love's hearts. Others send 18 for their own ends.
fn is_animal(kind: EntityKind) -> bool {
    data::generated::mobs::mob(kind)
        .is_some_and(|m| m.category == data::generated::mobs::MobCategory::Creature)
}
// <<< food (78)

/// Sounds and level events kept (the newest): a minute of a fight is well under this.
pub const SOUNDS_KEPT: usize = 64;

/// A sound the bot heard: by name, where (or on which entity), and when.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Heard {
    pub at_tick: u64,
    /// `entity.blaze.shoot`, from the generated sound registry.
    pub name: String,
    pub pos: Option<[f64; 3]>,
    pub entity: Option<i32>,
    pub volume: f32,
}

/// A level event: its id, its constant's name from the game, and where.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct LevelEventSeen {
    pub at_tick: u64,
    pub id: i32,
    pub name: Option<String>,
    pub pos: (i32, i32, i32),
    pub data: i32,
}

/// A registry entry's name by id, or `id:<n>` when the table lacks it.
fn registry_name(table: &[&str], id: i32) -> String {
    usize::try_from(id)
        .ok()
        .and_then(|i| table.get(i))
        .map_or_else(|| format!("id:{id}"), |n| (*n).to_owned())
}

/// A line of chat or screen text and where it came from.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub at_tick: u64,
    /// `system`, `action_bar`, `title` or `subtitle`.
    pub via: String,
    pub text: String,
}

/// A blast: where, when, and the knockback it gave the bot.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Blast {
    pub at_tick: u64,
    pub center: [f64; 3],
    pub knockback: Option<[f64; 3]>,
}

/// A crystal's removal and its blast within this many server ticks of each other are its
/// destruction (the same tick on a real server; a second of slack, as `observe`'s strikes).
pub const CRYSTAL_BLAST_TICKS: u64 = 20;
/// A blast this near a removed crystal's position is its own (the crystal explodes at its feet
/// position, `EndCrystal.hurtServer`).
pub const CRYSTAL_BLAST_NEAR: f64 = 1.0;
/// A destroyed crystal belongs to the spike whose centre column is this near, horizontally (the
/// crystal stands on the centre + 0.5, config/end.toml).
pub const CRYSTAL_SPIKE_NEAR: f64 = 2.0;

/// Whether a blast's centre is a removed crystal's own (`CRYSTAL_BLAST_NEAR`).
fn blast_near(center: [f64; 3], pos: [f64; 3]) -> bool {
    let d = [0, 1, 2].map(|i| center[i] - pos[i]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= CRYSTAL_BLAST_NEAR
}

/// A spike seen with no crystal this many world ticks running is one gone (20 s: a resume's
/// re-send of the crystals is done within about 80, race 46044026128 lane 0: untracked on tick
/// 40, every one sent again by tick 100).
pub const CRYSTAL_ABSENT_TICKS: u64 = 400;

/// Entity-event statuses kept per entity.
pub const ENTITY_STATUSES_KEPT: usize = 4;
/// Damage events kept per entity.
pub const ENTITY_HURTS_KEPT: usize = 4;

/// A damage event on another entity.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Hurt {
    pub at_tick: u64,
    pub damage_type: String,
    /// The bot was the cause (its swing or its arrow).
    pub by_bot: bool,
    // >>> pumpkin (issue 80)
    /// The entity that caused it (the packet's source cause, else its direct source), `None`
    /// for a hurt with no entity (water, a fall): only one with an entity sets an enderman's
    /// hurt-by target (`LivingEntity.hurtServer`, probe 46160185304).
    #[serde(default)]
    pub cause: Option<i32>,
    // <<< pumpkin
}

impl Entity {
    /// The velocity to lead on at the world's tick `now`: `seen_vel` while fresh, zero once no
    /// move has come for `SEEN_VEL_STALE_INTERVALS` intervals (it stood still), `None` with
    /// none seen.
    pub fn seen_vel_now(&self, now: u64) -> Option<[f64; 3]> {
        let v = self.seen_vel?;
        let at = self.seen_vel_at?;
        let stale = SEEN_VEL_STALE_INTERVALS * update_interval(self.kind);
        Some(if now.saturating_sub(at) > stale {
            [0.0; 3]
        } else {
            v
        })
    }

    /// A position sample at the world's tick `now` (a move, or a sync: issue 76's fact 5, a
    /// sync comes on an on-ground change too): the velocity over the samples of the last
    /// `SEEN_VEL_WINDOW_INTERVALS` intervals, from the oldest. When every gap among them is
    /// near a whole interval (moves on the cadence) the span is rounded to whole intervals, so
    /// a packet a tick late or early costs nothing; a stream with a gap under that (a move each
    /// tick: the server's `needsSync` or dirty data) takes the span as it is.
    fn sample_move(&mut self, now: u64) {
        let pos = self.pos;
        let every = update_interval(self.kind);
        let window = SEEN_VEL_WINDOW_INTERVALS * every;
        match self.seen_track.last_mut() {
            // Two packets in one of our ticks: one sample, the newest position.
            Some(last) if last.0 == now => last.1 = pos,
            Some(_) | None => self.seen_track.push((now, pos)),
        }
        self.seen_track
            .retain(|(t, _)| now.saturating_sub(*t) <= window);
        self.seen_from = Some((now, pos));
        let Some(&(then, from)) = self.seen_track.first().filter(|(t, _)| *t < now) else {
            return;
        };
        let span = now - then;
        let on_cadence = self
            .seen_track
            .windows(2)
            .all(|w| w[1].0.saturating_sub(w[0].0) + 1 >= every);
        let n = if on_cadence {
            ((span + every / 2) / every).max(1) * every
        } else {
            span
        };
        #[allow(clippy::cast_precision_loss)]
        let ticks = n as f64;
        let v = [
            (pos[0] - from[0]) / ticks,
            (pos[1] - from[1]) / ticks,
            (pos[2] - from[2]) / ticks,
        ];
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if speed.is_finite() && speed <= SEEN_VEL_MAX {
            self.seen_vel = Some(v);
            self.seen_vel_at = Some(now);
        } else {
            // A jump, not a walk: the history starts again here.
            self.sample_reset(now);
        }
    }

    /// The history started again at a teleport or a jump: this position the first sample.
    fn sample_reset(&mut self, now: u64) {
        self.seen_vel = None;
        self.seen_vel_at = None;
        self.seen_from = Some((now, self.pos));
        self.seen_track = vec![(now, self.pos)];
    }

    /// A living entity's health: metadata index 9, a float.
    pub fn health(&self) -> Option<f32> {
        match self.metadata.get(&9) {
            Some(MetaValue::Float(h)) => Some(*h),
            Some(_) | None => None,
        }
    }

    /// What an item entity holds: metadata index 8, an item stack (ItemEntity.DATA_ITEM).
    pub fn item(&self) -> Option<(ItemKind, i32)> {
        match self.metadata.get(&8) {
            Some(MetaValue::Item(s)) => s.stack().map(|(i, n)| (ItemKind::from_id(i), n)),
            Some(_) | None => None,
        }
    }

    /// A blaze's charge flag: its own metadata index 16, bit 0, set 1.4 to 3.5 s before its
    /// fireballs spawn, with no direction in it (clojurecraft dodge.clj, measured on 26.1.2;
    /// docs/problems/blaze.md). False for anything else or when not yet sent.
    pub fn blaze_charged(&self) -> bool {
        self.kind == EntityKind::Blaze
            && matches!(self.metadata.get(&16), Some(MetaValue::Byte(b)) if b & 1 == 1)
    }

    /// Whether its head points at `target` within `degrees` on the plane (`None` before any
    /// `rotate_head`): an enderman staring, a skeleton turned to aim. Yaw 0 faces +z, 90 faces
    /// -x, as the game counts it; clojurecraft takes 12 degrees as a stare.
    pub fn faces(&self, target: [f64; 3], degrees: f64) -> Option<bool> {
        let yaw = f64::from(self.head_yaw?);
        let (dx, dz) = (target[0] - self.pos[0], target[2] - self.pos[2]);
        let toward = (-dx).atan2(dz).to_degrees();
        let diff = (yaw - toward).rem_euclid(360.0);
        Some(diff.min(360.0 - diff) <= degrees)
    }

    /// The shared flags bitfield, metadata index 0 (on fire, sneaking, ...).
    pub fn flags(&self) -> u8 {
        match self.metadata.get(&0) {
            Some(MetaValue::Byte(b)) => *b,
            Some(_) | None => 0,
        }
    }

    // >>> barter (82): a piglin's state as the server sends it (brain/wire/wire-entity-metadata.md).
    // Indices from 26.1.2's `defineId` order (javap, probe 46181340289): Entity 0-7,
    // LivingEntity 8-14, Mob 15 (`DATA_MOB_FLAGS_ID`, a byte), AbstractPiglin 16
    // (`DATA_IMMUNE_TO_ZOMBIFICATION`), Piglin 17 (`DATA_BABY_ID`), 18 (charging a crossbow),
    // 19 (dancing). A brute is its own kind (`EntityKind::PiglinBrute`) and defines nothing more.

    /// A piglin or a brute.
    pub fn piglin(&self) -> bool {
        matches!(self.kind, EntityKind::Piglin | EntityKind::PiglinBrute)
    }

    /// A baby piglin (index 17): it takes gold and never trades. False for anything else, and
    /// before the server says.
    pub fn baby(&self) -> bool {
        self.kind == EntityKind::Piglin
            && matches!(self.metadata.get(&17), Some(MetaValue::Bool(true)))
    }

    /// A piglin admiring: something in its off hand (equipment slot 1). `PiglinAi` holds the
    /// item it admires there for its admire time and throws its trade when it lets go; a calm
    /// piglin's off hand is otherwise empty.
    pub fn admiring(&self) -> bool {
        self.kind == EntityKind::Piglin && self.equipment.contains_key(&1)
    }

    /// A piglin or brute with an attack target: the Mob flags' bit 4 (index 15), which
    /// `PiglinAi.updateActivity` sets every tick to whether its brain holds `ATTACK_TARGET`
    /// (`Mob.setAggressive`). The anger itself (`ANGRY_AT`) is brain memory the server never
    /// sends; this is its sign once it has picked a target.
    pub fn aggressive(&self) -> bool {
        self.piglin() && matches!(self.metadata.get(&15), Some(MetaValue::Byte(b)) if b & 4 != 0)
    }
    // <<< barter
}

// >>> food (78)
/// A food crop's growth (`World::crop_age`): wheat, carrots and potatoes grow 0 to 7,
/// beetroots 0 to 3 (the blocks report's `age` values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropAge {
    pub kind: BlockKind,
    pub age: u8,
    pub max: u8,
}

impl CropAge {
    /// Grown: its age is the highest (`CropBlock.isMaxAge`).
    pub fn ripe(self) -> bool {
        self.age >= self.max
    }
}
// <<< food (78)

/// Window 0: the player's inventory by menu slot (0 craft result, 1-4 grid, 5-8 armour, 9-35
/// main, 36-44 hotbar, 45 offhand).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    /// Every slot that holds something: the item and a count of at least 1.
    pub slots: BTreeMap<i16, (ItemKind, i32)>,
    /// The window's state id, echoed in every click.
    pub state_id: i32,
    /// The stack on the cursor.
    pub carried: Option<(ItemKind, i32)>,
    /// Slots whose components could not all be read (the rest of that frame was lost).
    pub truncated: u64,
    /// The same, by the component that stopped the read (what to read next, issue 16e).
    #[serde(default)]
    pub truncated_by: BTreeMap<String, u64>,
    /// The wear of each slot whose stack carries damage or a max damage (issue 16e: a pickaxe
    /// wearing out was invisible, blaze wall 7). A slot not here is unworn.
    #[serde(default)]
    pub wear: BTreeMap<i16, Wear>,
    /// The potion each slot's stack names (issue 85): a water bottle, an awkward potion and a
    /// fire resistance potion are all `Potion`, told apart only by this. A slot not here names
    /// none. Ids are the `minecraft:potion` registry's (`registries::POTION`).
    #[serde(default)]
    pub potions: BTreeMap<i16, u32>,
    /// The potion the stack on the cursor names.
    #[serde(default)]
    pub carried_potion: Option<u32>,
}

impl Inventory {
    /// The cursor as the server sent it: its stack and the potion it names.
    fn set_carried(&mut self, s: Option<Slot>) {
        self.carried = s.and_then(Self::stack);
        self.carried_potion = s.and_then(Slot::potion).filter(|_| self.carried.is_some());
    }

    /// The potion the stack in `slot` names, by registry name (issue 85).
    pub fn potion_at(&self, slot: i16) -> Option<&'static str> {
        let id = *self.potions.get(&slot)?;
        data::generated::registries::POTION
            .get(usize::try_from(id).ok()?)
            .copied()
    }

    fn stack(s: Slot) -> Option<(ItemKind, i32)> {
        let (item, count) = s.stack()?;
        (count > 0).then(|| (ItemKind::from_id(item), count))
    }

    /// A slot cut short, counted by the component it stopped at (coverage's row).
    fn count_cut(&mut self, s: Slot) {
        if s.truncated() {
            self.truncated += 1;
            *self
                .truncated_by
                .entry(s.stopped_at().unwrap_or("unknown").to_owned())
                .or_default() += 1;
        }
    }

    fn put(&mut self, slot: i16, s: Slot) {
        self.count_cut(s);
        match Self::stack(s) {
            Some(stack) => {
                self.slots.insert(slot, stack);
            }
            None => {
                self.slots.remove(&slot);
            }
        }
        match s
            .wear()
            .filter(|w| w.damage.is_some() || w.max_damage.is_some())
        {
            Some(w) if self.slots.contains_key(&slot) => {
                self.wear.insert(slot, w);
            }
            Some(_) | None => {
                self.wear.remove(&slot);
            }
        }
        match s.potion() {
            Some(p) if self.slots.contains_key(&slot) => {
                self.potions.insert(slot, p);
            }
            Some(_) | None => {
                self.potions.remove(&slot);
            }
        }
    }

    /// Every slot emptied (a whole-window refresh).
    fn clear(&mut self) {
        self.slots.clear();
        self.wear.clear();
        self.potions.clear();
    }

    /// Uses left on the stack in `slot`: its max damage (the component, else the item's
    /// default) less its damage. `None` for an empty slot or an item that does not wear.
    pub fn uses_left(&self, slot: i16) -> Option<i32> {
        let (item, _) = self.slots.get(&slot)?;
        let wear = self.wear.get(&slot).copied().unwrap_or_default();
        let max = wear
            .max_damage
            .unwrap_or_else(|| data::generated::item_props::max_damage(*item));
        (max > 0).then(|| max - wear.damage.unwrap_or(0))
    }

    /// The menu slot of a player-inventory index: 0-8 hotbar → 36-44, 9-35 main stay, 36-39
    /// armour (feet to head) → 8-5, 40 offhand → 45.
    pub fn menu_slot(index: i32) -> Option<i16> {
        let i = i16::try_from(index).ok()?;
        match i {
            0..=8 => Some(36 + i),
            9..=35 => Some(i),
            36..=39 => Some(8 - (i - 36)),
            40 => Some(45),
            _ => None,
        }
    }

    /// How many of an item the inventory holds.
    pub fn count(&self, item: ItemKind) -> i64 {
        self.slots
            .values()
            .filter(|(k, _)| *k == item)
            .map(|(_, n)| i64::from(*n))
            .sum()
    }
}

/// A block position, in whole blocks.
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// The column this block is in.
    pub fn chunk(self) -> ChunkPos {
        ChunkPos {
            x: self.x >> 4,
            z: self.z >> 4,
        }
    }

    /// The block containing a point (floor of each coordinate).
    pub fn containing(x: f64, y: f64, z: f64) -> Self {
        Self::new(x.floor() as i32, y.floor() as i32, z.floor() as i32)
    }
}

/// A chunk column's position, in columns (blocks / 16).
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

/// What the world folds: a packet from the server, or a tick of the loop's clock.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Packet(S2c),
    /// The loop's clock and a random seed: the only time and randomness the core sees
    /// (brain/ruststeve/decisions/sync-core-and-time.md).
    Tick {
        now_ms: u64,
        seed: u64,
    },
    /// What to press from now on: a script today, the planner from issue 09.
    Controls(Controls),
    /// Something to do that the server must answer (issue 10): dig, hold, click.
    Act(Act),
}

/// A dig's step (`player_action`'s status).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigStep {
    Start,
    Abort,
    Finish,
}

impl DigStep {
    fn status(self) -> i32 {
        match self {
            DigStep::Start => 0,
            DigStep::Abort => 1,
            DigStep::Finish => 2,
        }
    }
}

/// An act: a decision the world turns into packets and remembers the sending of, so what the
/// server answers can be matched to it (brain/ruststeve/design/digging.md, crafting-window.md).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Dig {
        step: DigStep,
        pos: BlockPos,
        face: i8,
    },
    /// Select hotbar slot 0-8.
    Hold {
        slot: u8,
    },
    /// A click in the open window (window 0 when none is), predicting nothing, stamped with that
    /// window's last state id.
    Click {
        slot: i16,
        button: i8,
        mode: i32,
    },
    CloseWindow,
    Swing,
    /// Ask for window 0 again: a click with a state id the server never has, on slot -1 (which
    /// does nothing), so the server answers with the whole window (clojurecraft's
    /// `resync-click`). After a missed click.
    Resync,
    /// Right-click a block's face with the main hand (`use_item_on`, issue 11a): place the held
    /// block against it, or open the block (a crafting table).
    UseOn {
        pos: BlockPos,
        face: i8,
    },
    /// Melee an entity (775's `attack` packet, issue 12a).
    Attack {
        entity: i32,
    },
    /// Start using the held item, aimed by the body's look (eating starts here).
    UseItem,
    /// Let go of the use key (`player_action` status 5).
    ReleaseUse,
    /// Respawn after a death (`client_command` 0): the death is cleared and the body waits for
    /// the server's next position (the marathon keeps playing through deaths).
    Respawn,
    /// Start using the off-hand item (`use_item` with hand 1), aimed by the body's look: a
    /// shield is raised and stays up until `ReleaseUse` (docs/problems/shield.md).
    UseOffHand,
    // >>> barter (82)
    /// Drop one item of the selected hotbar slot (`player_action` status 4, `DROP_ITEM`): the
    /// server's `drop(false)` throws it from the eye less 0.3, 0.3 a tick along the look the
    /// server last heard (so the look goes out a tick before), with up to 0.02 of random spread
    /// and 0.1 up, and a pickup delay of 40 ticks (`LivingEntity.createItemStackToDrop`).
    DropOne,
    /// Right-click an entity with the main hand (`interact`, issue 82: a gold ingot handed to a
    /// piglin), within the server's reach of its box.
    Interact {
        entity: i32,
    },
    // <<< barter
    // >>> beds (79)
    /// Get out of the bed (`player_command` STOP_SLEEPING, `handlePlayerCommand` wakes the player).
    LeaveBed,
    // <<< beds (79)
}

/// A window the server opened (`open_screen`, issue 11a): its id, menu type (an index into
/// `data::generated::registries::MENU`), slots and state id. The player's inventory is its last 36
/// slots, mirrored into window 0's view as they change.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub id: i32,
    pub menu: i32,
    pub slots: BTreeMap<i16, (ItemKind, i32)>,
    pub size: i16,
    pub state_id: i32,
    /// Its properties as the server last sent them (`container_set_data`): a furnace's 0 lit
    /// time left, 1 lit total, 2 cook progress, 3 cook total (issue 13a).
    #[serde(default)]
    pub properties: BTreeMap<i16, i16>,
    /// The block it was opened from: the last `Act::UseOn` before its `open_screen` (issue 77,
    /// a chest's window says nothing of its block).
    #[serde(default)]
    pub block: Option<BlockPos>,
    /// The potion each of its slots' stacks names (issue 85: a brewing stand's bottles).
    #[serde(default)]
    pub potions: BTreeMap<i16, u32>,
}

impl Window {
    /// Window 0's slot for one of this window's inventory slots (its last 36: main 27, hotbar 9).
    pub fn inventory_slot(&self, slot: i16) -> Option<i16> {
        let first = self.size - 36;
        (self.size > 36 && slot >= first && slot < self.size).then_some(9 + slot - first)
    }
}

/// A click sent and not yet answered: the window's state id when it went, and when.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingClick {
    /// The window it went to (0, or the open window).
    #[serde(default)]
    pub window: i32,
    pub slot: i16,
    pub state_id: i32,
    pub at_tick: u64,
}

/// An item picked up by the bot (`take_item_entity` naming it).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pickup {
    pub at_tick: u64,
    pub item_entity: i32,
    pub amount: i32,
}

/// What the world asks the shell to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Send(C2s),
    /// Compress every frame written from now on.
    SetCompression(i32),
}

impl From<Out> for Effect {
    fn from(o: Out) -> Self {
        match o {
            Out::Send(p) => Effect::Send(p),
            Out::SetCompression(t) => Effect::SetCompression(t),
        }
    }
}

// >>> recovery (issue 81)
/// Where the bot last died, when, and what it held (issue 81, death recovery): taken at the bot's
/// own `player_combat_kill`, which the server sends before it drops the inventory
/// (`ServerPlayer.die`), so the slots still hold what fell. Its own position and its own
/// inventory: nothing here is read from data the bot has not been sent about itself.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct DiedAt {
    /// The feet's position at the death.
    pub pos: [f64; 3],
    /// The dimension it died in (`minecraft:overworld`).
    pub dimension: String,
    /// The world's own tick (`World::ticks`) and the session's server tick at the death.
    pub tick: u64,
    pub server_tick: u64,
    /// Every stack held, armour and off hand included, by kind (summed).
    pub held: Vec<(ItemKind, i32)>,
    /// The death message's key (`death.attack.lava`) and its killer's name, if any.
    pub key: Option<String>,
    pub by: Option<String>,
    /// Whether the feet stood under the open sky (`stage::open_sky`), and the day time, at the
    /// death: a death in a cave or at night is a death in the dark.
    #[serde(default)]
    pub open_sky: bool,
    #[serde(default)]
    pub day_time: Option<i64>,
}
// <<< recovery (issue 81)

/// The dimension the player is in.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Dimension {
    /// The dimension type's index in the synced registry (sorted by name: 3 is the Nether).
    pub type_id: i32,
    /// The level's name, `minecraft:the_nether`.
    pub name: String,
    /// The lowest block y and the height, from the generated dimension types; `None` for a
    /// type id the table lacks.
    pub min_y: Option<i32>,
    pub height: Option<u32>,
}

impl Dimension {
    fn new(type_id: i32, name: &str) -> Self {
        let row = usize::try_from(type_id)
            .ok()
            .and_then(|i| DIMENSION_TYPES.get(i));
        Self {
            type_id,
            name: name.to_owned(),
            min_y: row.map(|d| d.min_y),
            height: row.map(|d| d.height),
        }
    }
}

/// The player's own body, as the server last said.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Player {
    /// The entity id the play login gave the player.
    pub entity_id: Option<i32>,
    /// Feet position, from the server's teleports (`player_position`, relative flags applied).
    pub pos: Option<[f64; 3]>,
    pub yaw: f32,
    pub pitch: f32,
    /// Health 0-20, food 0-20 and saturation, from `set_health`; `None` before the first.
    pub health: Option<f32>,
    pub food: Option<i32>,
    pub saturation: Option<f32>,
    /// The air supply, 300 full (the player's own metadata index 1), and whether it is on fire
    /// (index 0, bit 0), as the server last said (issue 12a).
    #[serde(default)]
    pub air: Option<i32>,
    #[serde(default)]
    pub on_fire: bool,
    /// Whether the server holds the player sprinting (index 0, bit 0x08,
    /// `Entity.FLAG_SPRINTING`), as it last said: `None` before it said. The server sets it
    /// only from our `player_command`, so this is its word on what we reported (issue 56).
    #[serde(default)]
    pub sprinting: Option<bool>,
    /// Items finished using (an eat: entity event 9 for the bot), counted.
    #[serde(default)]
    pub uses_finished: u64,
    /// Effects on the bot by name: amplifier and the server tick it ends (issue 16e).
    #[serde(default)]
    pub effects: BTreeMap<String, (i32, u64)>,
    /// Its attributes as the server holds them (`armor`, `max_health`): the game's value from
    /// the base and every modifier (`protocol::Attribute::value`).
    #[serde(default)]
    pub attributes: BTreeMap<String, f64>,
    /// The server thinks it is in a fight (`player_combat_enter` until `_end`).
    #[serde(default)]
    pub in_combat: bool,
    /// Experience: level and total points.
    #[serde(default)]
    pub experience: Option<(i32, i32)>,
    // >>> beds (79)
    /// The bed it sleeps in, as the server last said (its own entity data index 14,
    /// `LivingEntity.SLEEPING_POS_ID`, an optional block pos): `Some` while asleep.
    #[serde(default)]
    pub sleeping: Option<(i32, i32, i32)>,
    /// Its pose (index 6, `Entity.DATA_POSE`; 2 is `Pose.SLEEPING`), `None` before it is sent.
    #[serde(default)]
    pub pose: Option<i32>,
    /// The server said the respawn point is set (`block.minecraft.set_spawn`, sent by
    /// `ServerPlayer.setRespawnPosition` from a bed's use): the server tick, and the block the
    /// last `UseOn` went to (the bed).
    #[serde(default)]
    pub respawn_set: Option<(u64, Option<BlockPos>)>,
    // <<< beds (79)
}

// >>> boats (73)
/// The boat under the bot: its entity id and the motion the client owns.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Riding {
    pub vehicle: i32,
    pub boat: Boat,
}

/// The rider's feet over the hull's bottom: `Boat.rideHeight` is a third of the hull's height
/// (26.1.2 jar, probe 46961730374), less the player's vehicle attachment, 0.6
/// (`Avatar.DEFAULT_VEHICLE_ATTACHMENT`, checked by the boarding parity row: the server's
/// teleport on boarding says where it puts the rider).
pub const RIDER_RISE: f64 = boat::HEIGHT / 3.0 - 0.6;

/// A boat with paddles and one seat the bot can use: not a raft (another seat height) and not a
/// chest boat.
pub fn is_boat(kind: EntityKind) -> bool {
    kind.name()
        .is_some_and(|n| n.ends_with("_boat") && !n.ends_with("_chest_boat"))
}
// <<< boats

/// The world value.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct World {
    /// The protocol upkeep: state, keep-alives, server ticks. Its replies become effects.
    pub session: Session,
    /// The current dimension: set by the play login, changed by a respawn.
    pub dimension: Option<Dimension>,
    /// Chunk columns of the current dimension, as received: added by `level_chunk_with_light`,
    /// dropped by `forget_level_chunk` or a change of dimension. Shared with readers by `Arc`.
    pub columns: BTreeMap<ChunkPos, Arc<Column>>,
    /// Block changes over the columns, by column: set by `block_update` and
    /// `section_blocks_update`, dropped when the column is resent or forgotten.
    pub overlay: BTreeMap<ChunkPos, BTreeMap<BlockPos, u32>>,
    pub player: Player,
    /// Entities of the current dimension by id: added by `add_entity` (never the player's own
    /// id), moved by moves, syncs and teleports, given metadata by `set_entity_data`, dropped by
    /// `remove_entities` or a change of dimension. One entry per id by construction.
    pub entities: BTreeMap<i32, Entity>,
    /// Moves and data for ids the world does not hold: counted, never invented.
    pub unknown_entity_updates: u64,
    /// Entity-data reads cut short, by the serializer they stopped at (issue 16e).
    #[serde(default)]
    pub metadata_unread: BTreeMap<String, u64>,
    /// Window 0, the player's own inventory.
    pub inventory: Inventory,
    /// Sightings of watched blocks seen with an exposed face, all dimensions, never retracted.
    pub memory: Memory,
    /// The loop clock and seed of the last tick.
    pub now_ms: u64,
    pub seed: u64,
    /// The body physics moves: placed by the server's teleport (velocity zeroed), stepped every
    /// tick once its column is loaded, cleared by a change of dimension.
    pub body: Option<Body>,
    /// What is pressed: set by `Event::Controls` (a script today, the planner from issue 09).
    pub controls: Controls,
    /// Ticks the world has stepped, and what was last reported: the movement packets go out
    /// when position or look changed, else status-only once every 20 ticks (vanilla's rule).
    pub ticks: u64,
    pub sent_pos: Option<[f64; 3]>,
    pub sent_look: Option<(f32, f32)>,
    pub sent_tick: u64,
    /// The keys last reported to the server (`C2s::PlayerInput`'s bits): a new report goes out
    /// only when they change, as the client's `lastSentInput` does.
    #[serde(default)]
    pub sent_input: u8,
    /// Whether the server was last told the bot sprints (`player_command` START or STOP), as
    /// the client's `wasSprinting`: a report goes out when the body's sprint differs from it.
    #[serde(default)]
    pub sent_sprinting: bool,
    // >>> boats (73)
    /// The boat the bot rides and controls, from `set_passengers` until it leaves.
    #[serde(default)]
    pub riding: Option<Riding>,
    /// Boats boarded, and poses the server set on one it refused (`move_vehicle`).
    #[serde(default)]
    pub boarded: u64,
    #[serde(default)]
    pub boat_corrections: u64,
    // <<< boats
    /// Hits on the bot in the last `HITS_KEPT_TICKS` server ticks, oldest first.
    #[serde(default)]
    pub hits: Vec<Hit>,
    /// Sounds heard, newest last (`SOUNDS_KEPT`): what the bot hears out of sight (issue 16e).
    #[serde(default)]
    pub sounds: Vec<Heard>,
    /// Level events, newest last (`SOUNDS_KEPT`): 1018 a blaze shooting, 1015 a ghast's warning.
    #[serde(default)]
    pub level_events: Vec<LevelEventSeen>,
    /// Blasts heard and felt, newest last (`SOUNDS_KEPT`).
    #[serde(default)]
    pub explosions: Vec<Blast>,
    /// End crystals removed with no explosion at their spot yet, (tick, position), newest last:
    /// the server removes a crystal before its blast (`EndCrystal.hurtServer`: `remove`, then
    /// `explode`), so a removal waits `CRYSTAL_BLAST_TICKS` for one (issue 20 part 2).
    #[serde(default)]
    pub crystals_removed: Vec<(u64, [f64; 3])>,
    /// Spikes (centre columns) seen with no crystal on them, since this world tick: the bot
    /// within `stage::CRYSTALS_NEAR` of the fountain (every crystal then inside the tracking
    /// distance) and the spike's column loaded. Held `CRYSTAL_ABSENT_TICKS`, it is a crystal gone
    /// that the bot did not see go (a development start's RCON kill, a synthetic island). Counted
    /// from `ticks` before its increment: recorded on the `CRYSTAL_ABSENT_TICKS` + 1th tick.
    #[serde(default)]
    pub crystals_absent: BTreeMap<(i32, i32), u64>,
    /// Each spawner's mob from its block-entity data (`blaze`): which spawner is the blaze one,
    /// with no blaze in sight (blaze wall 4 took a dungeon spawner for it).
    #[serde(default)]
    pub spawner_mobs: BTreeMap<(i32, i32, i32), String>,
    /// Blocks cracking under another's digging, by position: (breaker, stage, server tick).
    #[serde(default)]
    pub cracks: BTreeMap<(i32, i32, i32), (i32, i8, u64)>,
    /// The bot's last hurt flash: server tick and the yaw the blow came from.
    #[serde(default)]
    pub hurt_from: Option<(u64, f32)>,
    /// Item cooldowns by group (`ender_pearl`): the server tick each ends.
    #[serde(default)]
    pub cooldowns: BTreeMap<String, u64>,
    /// Game events, newest last (`SOUNDS_KEPT`): server tick, id, its name, parameter.
    #[serde(default)]
    pub game_events: Vec<(u64, u8, Option<String>, f32)>,
    /// The game said the run is won (`win_game`, after the dragon).
    #[serde(default)]
    pub won: bool,
    // >>> E1 (issue 20b)
    /// The server tick the dragon was first seen dead: entity event 3 on an `ender_dragon`
    /// (LivingEntity.die at the killing blow, the 26.1.2 jar) or, in the End, the dragon's boss
    /// bar removed (EnderDragonFight.setDragonKilled hides it after the 200-tick death). The
    /// `win` stage asks for it before `won`.
    #[serde(default)]
    pub dragon_dead: Option<u64>,
    /// Attacks the bot has sent (`Act::Attack`), and the last one's server tick and target id
    /// (a dragon part's id is not an entity of its own): the ledger's strikes.
    #[serde(default)]
    pub attacks_sent: u64,
    #[serde(default)]
    pub last_attack: Option<(u64, i32)>,
    // <<< E1
    // >>> barter (82)
    /// Single items dropped (`Act::DropOne`) and entity right-clicks (`Act::Interact`) sent.
    #[serde(default)]
    pub drops_sent: u64,
    #[serde(default)]
    pub interacts_sent: u64,
    // <<< barter
    /// Chat and the screen's text, newest last (`SOUNDS_KEPT`).
    #[serde(default)]
    pub chat: Vec<ChatLine>,
    // >>> 76 (bow-mobs wall 14): the kept lists stop growing at `SOUNDS_KEPT`, so a reader that
    // diffed their lengths saw nothing new after the 64th; these count every one ever kept.
    #[serde(default)]
    pub sounds_heard: u64,
    #[serde(default)]
    pub level_events_seen: u64,
    #[serde(default)]
    pub chat_seen: u64,
    // <<< 76
    /// Boss bars by uuid: name and health 0 to 1 (the dragon's, issue 20).
    #[serde(default)]
    pub bosses: BTreeMap<[u8; 16], (String, f32)>,
    /// The chunk the server centres the view on, the view radius, and the simulation distance
    /// (mobs beyond it do not move: issue 17's frozen endermen).
    #[serde(default)]
    pub chunk_center: Option<(i32, i32)>,
    #[serde(default)]
    pub view_radius: Option<i32>,
    #[serde(default)]
    pub simulation_distance: Option<i32>,
    /// Chunks whose biomes the server changed since the run began.
    #[serde(default)]
    pub biome_updates: u64,
    /// The biome registry's names in the server's order (`registry_data`, issue 17b): a
    /// chunk's biome ids index it. Empty until it comes; `biome` then falls back to the
    /// generated table.
    #[serde(default)]
    pub biome_registry: Vec<String>,
    /// The server's account of the bot's death (`player_combat_kill`); the run ends there.
    #[serde(default)]
    pub death: Option<Death>,
    // >>> recovery (issue 81)
    /// The bot's last death: where, when and what it held; kept through the respawn (the
    /// recovery task reads it), replaced by the next death.
    #[serde(default)]
    pub died_at: Option<DiedAt>,
    // <<< recovery (issue 81)
    /// The highest stage the world has held during the run (items get spent, so it only
    /// rises): raised on every tick.
    #[serde(default)]
    pub stage_reached: Option<Stage>,
    /// This world's bot runs the current route (armour and a sword before the portal) whatever
    /// config/route.toml's switch says: set only by an exact case cut from a recording made on
    /// that route (bot::case, `route = "current"`), so the sim replays the plan its bot ran.
    /// False everywhere else: the compiled switch decides (`World::lean_route`).
    #[serde(default)]
    pub route_current: bool,
    /// The selected hotbar slot (0-8): set by the server's `set_held_slot` and by the bot's own
    /// `Act::Hold`.
    #[serde(default)]
    pub held: u8,
    /// The last block-action sequence sent, and the highest the server has acknowledged.
    #[serde(default)]
    pub sequence_sent: i32,
    #[serde(default)]
    pub sequence_acked: i32,
    /// Pickups by the bot in the last minute of server ticks, oldest first.
    #[serde(default)]
    pub pickups: Vec<Pickup>,
    // >>> barter (82)
    /// Every item entity picked up near the bot in the last minute of server ticks, by anyone,
    /// oldest first: (server tick, the item entity, the collector) from `take_item_entity`. A
    /// piglin taking back what it threw, or another mob taking a drop, shows here.
    #[serde(default)]
    pub item_takes: Vec<(u64, i32, i32)>,
    // <<< barter
    /// The click waiting for the server's answer: answered when window 0's state id moves.
    #[serde(default)]
    pub click: Option<PendingClick>,
    /// Clicks sent and answered.
    #[serde(default)]
    pub clicks_sent: u64,
    #[serde(default)]
    pub clicks_answered: u64,
    /// The window open besides the inventory (issue 11a).
    #[serde(default)]
    pub window: Option<Window>,
    /// The window last closed by the client: the server may still answer a click made in it
    /// after the close went out (a furnace's take answered over two ticks, issue 13a), and what
    /// such an answer puts in the player's slots is still the player's.
    #[serde(default)]
    pub closed_window: Option<Window>,
    /// The block the last `Act::UseOn` clicked: the window a server opens next is that block's
    /// (issue 77).
    #[serde(default)]
    pub used_on: Option<BlockPos>,
    /// Entities the bot struck that the server then said died (entity event 3) (issue 12a):
    /// other deaths in view (another player's kill, a player in lava) are not the bot's.
    #[serde(default)]
    pub kills: u64,
    /// The level's game time from the newest `set_time`.
    #[serde(default)]
    pub game_time: Option<i64>,
    /// The overworld clock from the newest `set_time` that carried it: its total ticks, the
    /// game time it came with and its rate. `day_time` runs it on from there.
    #[serde(default)]
    pub day_clock: Option<DayClock>,
    // >>> food (78)
    /// The last use of a held fishing rod (`Act::UseItem` with a rod in the main hand): a cast
    /// when the bot had no bobber out, else a reel of that bobber. With the casts and reels
    /// counted, for the ledger and so a reel is sent once per bite.
    #[serde(default)]
    pub last_rod: Option<RodUse>,
    #[serde(default)]
    pub rod_casts: u64,
    #[serde(default)]
    pub rod_reels: u64,
    // <<< food (78)
    // >>> seen (gen)
    /// Rays the seen rule's judgements spent this tick (`memory::sight::LOAD_RAYS` a tick):
    /// renewed by the look round each tick.
    #[serde(default)]
    pub sight_rays_spent: usize,
    /// Look rounds so far: turns the pending lists' far window (`rejudge`).
    #[serde(default)]
    pub sight_looks: u64,
    /// Faces of watched cells, signs and fluid sources that no source saw when judged, by chunk
    /// column: judged again at each look round, nearest first (`look_round`).
    #[serde(default)]
    pub sight_pending: BTreeMap<(i32, i32), std::collections::BTreeSet<memory::Cell>>,
    /// The same for fluid sources and for biome signs, each apart, so a lava sea's sources or a
    /// valley's thousands of sign faces never crowd out a fortress's bricks.
    #[serde(default)]
    pub sight_pending_sources: BTreeMap<(i32, i32), std::collections::BTreeSet<memory::Cell>>,
    #[serde(default)]
    pub sight_pending_signs: BTreeMap<(i32, i32), std::collections::BTreeSet<memory::Cell>>,
    // <<< seen (gen)
}

// >>> food (78)
/// A fishing rod used (`World::last_rod`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RodUse {
    /// World ticks when it went.
    pub at_tick: u64,
    /// The bobber it reeled in; `None` for a cast.
    pub reeled: Option<i32>,
}
// <<< food (78)

/// The overworld clock as last told (`protocol::OVERWORLD_CLOCK`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct DayClock {
    pub total_ticks: i64,
    pub game_time: i64,
    /// Clock ticks per game tick: 1, or 0 with the day cycle stopped.
    pub rate: f32,
}

/// Ticks between status-only movement packets when nothing moved: once a second.
const STATUS_ONLY_EVERY: u64 = 20;

/// The sprint bit of an entity's shared flags, data index 0 (`Entity.FLAG_SPRINTING` = 3, so
/// `1 << 3`; the game's table: 0 on fire, 1 crouching, 3 sprinting, 4 swimming).
pub const FLAG_SPRINTING: u8 = 1 << 3;

impl World {
    /// The lean route is in force for this world's bot: the compiled switch
    /// (config/route.toml), unless an exact case holds its bot to the current route.
    pub fn lean_route(&self) -> bool {
        stage::ROUTE_LEAN && !self.route_current
    }

    pub fn new() -> Self {
        Self::default()
    }

    // >>> E9 (issue 20 part 2): a crystal is gone only when destroyed, never when untracked.
    /// A crystal removed: destroyed if a blast at its spot came just before, else held for one.
    fn crystal_removed(&mut self, pos: [f64; 3]) {
        let now = self.session.server_ticks;
        let blast = self
            .explosions
            .iter()
            .any(|b| b.at_tick + CRYSTAL_BLAST_TICKS >= now && blast_near(b.center, pos));
        if blast {
            self.crystal_destroyed(pos);
            return;
        }
        self.crystals_removed
            .retain(|(t, _)| t + CRYSTAL_BLAST_TICKS >= now);
        self.crystals_removed.push((now, pos));
    }

    /// A blast: every crystal removed just before at its spot was destroyed by it.
    fn crystal_blast(&mut self, center: [f64; 3]) {
        let now = self.session.server_ticks;
        let (hit, kept): (Vec<_>, Vec<_>) = self
            .crystals_removed
            .iter()
            .filter(|(t, _)| t + CRYSTAL_BLAST_TICKS >= now)
            .partition(|(_, p)| blast_near(center, *p));
        self.crystals_removed = kept;
        for (_, p) in hit {
            self.crystal_destroyed(p);
        }
    }

    /// Each spike with no crystal on it, seen as `crystals_absent` says: held
    /// `CRYSTAL_ABSENT_TICKS`, recorded gone. Any break (a crystal there, the bot far off, the
    /// column unloaded, out of the End) starts it again.
    fn crystals_absent_tick(&mut self) {
        let near = stage::in_end(self)
            && stage::from_fountain(self).is_some_and(|d| d <= stage::CRYSTALS_NEAR);
        let now = self.ticks;
        let done = self.memory.crystals_destroyed().clone();
        for [x, z] in stage::SPIKES {
            let loaded = self.columns.contains_key(&ChunkPos {
                x: x.div_euclid(16),
                z: z.div_euclid(16),
            });
            let crystal = self.entities.values().any(|e| {
                e.kind == EntityKind::EndCrystal
                    && !e.dead
                    && (e.pos[0] - (f64::from(x) + 0.5)).hypot(e.pos[2] - (f64::from(z) + 0.5))
                        <= CRYSTAL_SPIKE_NEAR
            });
            if !near || !loaded || crystal || done.contains(&(x, z)) {
                self.crystals_absent.remove(&(x, z));
                continue;
            }
            let since = *self.crystals_absent.entry((x, z)).or_insert(now);
            if now >= since + CRYSTAL_ABSENT_TICKS {
                self.memory.record_crystal_destroyed((x, z));
                self.crystals_absent.remove(&(x, z));
            }
        }
    }

    /// Record the spike under a destroyed crystal; one off every spike is not counted.
    fn crystal_destroyed(&mut self, pos: [f64; 3]) {
        let spike = stage::SPIKES.iter().find(|[x, z]| {
            (pos[0] - (f64::from(*x) + 0.5)).hypot(pos[2] - (f64::from(*z) + 0.5))
                <= CRYSTAL_SPIKE_NEAR
        });
        if let Some([x, z]) = spike {
            self.memory.record_crystal_destroyed((*x, *z));
        }
    }
    // <<< E9

    /// The time of day, 0 to 23,999 (`time`'s helpers read it): the overworld clock as last
    /// told, run on by the game ticks since at its rate, so a `set_time` that leaves the clock
    /// out still moves it. `None` before any `set_time` with the overworld clock.
    pub fn day_time(&self) -> Option<i64> {
        let c = self.day_clock?;
        let since = self
            .game_time
            .unwrap_or(c.game_time)
            .saturating_sub(c.game_time);
        let ran = (since as f64 * f64::from(c.rate)).floor() as i64;
        Some(time::of_day(c.total_ticks.saturating_add(ran)))
    }

    // >>> beds (79)
    /// The days the overworld clock has run, `day_time`'s clock divided by `DAY_TICKS`: one
    /// number for a whole day and the night that follows it up to midnight, so a night is named
    /// by its dusk's day. `None` before any `set_time` with the overworld clock.
    pub fn day_count(&self) -> Option<i64> {
        let c = self.day_clock?;
        let since = self
            .game_time
            .unwrap_or(c.game_time)
            .saturating_sub(c.game_time);
        let ran = (since as f64 * f64::from(c.rate)).floor() as i64;
        Some(
            c.total_ticks
                .saturating_add(ran)
                .div_euclid(time::DAY_TICKS),
        )
    }
    // <<< beds (79)

    /// Night now (`time::is_night`); `None` while the time is unknown.
    pub fn is_night(&self) -> Option<bool> {
        self.day_time().map(time::is_night)
    }

    /// Fold one event; return what the shell must do, in order.
    pub fn step(&mut self, e: &Event) -> Vec<Effect> {
        let out = match e {
            Event::Tick { now_ms, seed } => {
                self.now_ms = *now_ms;
                self.seed = *seed;
                // Only the stages above the one reached, and the two that scan the sightings of 25
                // chunk columns (fortress, spawner) once a second: in a fortress the scan is
                // thousands of sightings a tick (callgrind of a replay of race 45350933958 lane 1:
                // `Stage::highest` -> `kind_near` -> `Memory::in_column`).
                let scans = self.ticks.is_multiple_of(stage::STAGE_EVERY_TICKS);
                self.crystals_absent_tick();
                if let Some(s) = Stage::highest_above(self, self.stage_reached, scans) {
                    self.stage_reached = Some(s);
                }
                self.tick()
            }
            Event::Controls(c) => {
                self.controls = *c;
                Vec::new()
            }
            Event::Act(a) => self.act(*a),
            Event::Packet(p) => {
                self.fold(p);
                self.session
                    .on_packet(p)
                    .into_iter()
                    .map(Effect::from)
                    .collect()
            }
        };
        // >>> seen (gen)
        self.seen_hook(e);
        // <<< seen (gen)
        out
    }

    /// What collides at a block, for physics: a full cube, a flat box's top, or nothing. An
    /// unloaded block counts as a full cube, so the body never falls out of the world.
    pub fn solid(&self, x: i32, y: i32, z: i32) -> Option<f64> {
        let Some(state) = self.state_at(BlockPos::new(x, y, z)) else {
            return Some(1.0);
        };
        match data::block_of_state(state).and_then(collision) {
            Some(Collision::Empty) => None,
            Some(Collision::Partial { top }) => Some(top),
            Some(Collision::Full) | None => Some(1.0),
        }
    }

    /// What the block at a cell does to a body moving on it, for physics: its speed and jump
    /// factors from the generated table (soul sand 0.4, honey 0.4 and 0.5), and whether it is
    /// water or a bubble column. An unloaded block is plain.
    pub fn surface(&self, x: i32, y: i32, z: i32) -> Surface {
        let Some(state) = self.state_at(BlockPos::new(x, y, z)) else {
            return Surface::PLAIN;
        };
        let Some(block) = data::block_of_state(state) else {
            return Surface::PLAIN;
        };
        let m = movement(block);
        Surface {
            speed_factor: f64::from(m.speed_factor),
            jump_factor: f64::from(m.jump_factor),
            wet: matches!(block, BlockKind::Water | BlockKind::BubbleColumn),
            // Issue 72: climbable, with a ladder's facing.
            climb: physics::Climb::of(
                block.name().unwrap_or(""),
                data::state_property(state, "facing"),
            ),
        }
    }

    /// The fluid at a block, for physics: water or lava and its level (the block state's
    /// `level` property; unloaded is no fluid).
    pub fn fluid(&self, x: i32, y: i32, z: i32) -> Option<Fluid> {
        let state = self.state_at(BlockPos::new(x, y, z))?;
        let kind = match data::block_of_state(state)? {
            BlockKind::Water => FluidKind::Water,
            BlockKind::Lava => FluidKind::Lava,
            _ => return None,
        };
        let first = data::block_of_state(state)?.info()?.first_state;
        let level = u8::try_from(state.checked_sub(first)?).ok()?;
        Some(Fluid { kind, level })
    }

    // >>> food (78)
    /// A food crop's growth at a block (issue 78): its kind, its `age` and the highest age, read
    /// from the generated block state table as `fluid` reads `level` (the state's offset from
    /// the block's first state, the last property counting fastest), never a literal state id.
    /// `None` for an unloaded block or any block but wheat, carrots, potatoes and beetroots.
    pub fn crop_age(&self, pos: BlockPos) -> Option<CropAge> {
        let state = self.state_at(pos)?;
        let kind = data::block_of_state(state)?;
        if !matches!(
            kind,
            BlockKind::Wheat | BlockKind::Carrots | BlockKind::Potatoes | BlockKind::Beetroots
        ) {
            return None;
        }
        let info = kind.info()?;
        let offset = state.checked_sub(info.first_state)?;
        let at = info.properties.iter().position(|p| p.name == "age")?;
        let after: usize = info
            .properties
            .iter()
            .skip(at + 1)
            .map(|p| p.values.len().max(1))
            .product();
        let values = info.properties.get(at)?.values;
        let index = usize::try_from(offset).ok()? / after % values.len().max(1);
        let age = values.get(index)?.parse().ok()?;
        let max = values.last()?.parse().ok()?;
        Some(CropAge { kind, age, max })
    }

    /// The bot's own fishing bobber in the world, by id: the one whose angler is the player
    /// (`Bobber::owner`). A rod use casts when there is none and reels it in when there is one
    /// (`FishingRodItem.use`): `Act::UseItem` either way, never held.
    pub fn own_bobber(&self) -> Option<(i32, &Entity)> {
        let me = self.player.entity_id?;
        self.entities
            .iter()
            .find(|(_, e)| !e.dead && e.bobber.is_some_and(|b| b.owner == Some(me)))
            .map(|(id, e)| (*id, e))
    }

    /// Whether an animal is in love now (`Entity::in_love_until` not yet passed).
    pub fn in_love(&self, e: &Entity) -> bool {
        e.in_love_until
            .is_some_and(|t| t > self.session.server_ticks)
    }

    /// A use of the held item: with a fishing rod in the main hand, a cast when the bot has no
    /// bobber out and a reel of the one it has (`FishingRodItem.use`), recorded and counted.
    fn rod_used(&mut self) {
        let held = self.inventory.slots.get(&(36 + i16::from(self.held)));
        if held.is_none_or(|(k, _)| *k != ItemKind::FishingRod) {
            return;
        }
        let reeled = self.own_bobber().map(|(id, _)| id);
        match reeled {
            Some(_) => self.rod_reels += 1,
            None => self.rod_casts += 1,
        }
        self.last_rod = Some(RodUse {
            at_tick: self.ticks,
            reeled,
        });
    }

    /// Whether a reel of the bot's bobber `id` has gone already (the server's removal of it can
    /// take a tick or two to come back: a second use meanwhile would cast again).
    pub fn reeled(&self, id: i32) -> bool {
        self.last_rod.is_some_and(|r| r.reeled == Some(id))
    }
    // <<< food (78)

    /// The keys held, as the server is told them: forward, backward, left, right, jump, shift and
    /// sprint from the controls (`Input`'s flags 1, 2, 4, 8, 16, 32, 64; issue 70 added the back
    /// and strafe keys). The server keeps them and reads only shift (`handlePlayerInput`). The
    /// sprint bit is the key held
    /// (`KeyboardInput.tick` builds the `Input` from `keySprint.isDown()`), not whether the
    /// body sprints: that is `player_command`'s (`report_sprint`).
    pub fn input_flags(controls: &Controls) -> u8 {
        (if controls.forward { INPUT_FORWARD } else { 0 })
            | (if controls.back { INPUT_BACKWARD } else { 0 })
            | (if controls.left { INPUT_LEFT } else { 0 })
            | (if controls.right { INPUT_RIGHT } else { 0 })
            | (if controls.jump { INPUT_JUMP } else { 0 })
            | (if controls.sneak { INPUT_SHIFT } else { 0 })
            | (if controls.sprint { INPUT_SPRINT } else { 0 })
    }

    /// One tick of the body: the keys when they changed, physics, then the movement packet
    /// vanilla would send.
    fn tick(&mut self) -> Vec<Effect> {
        self.ticks += 1;
        let Some(body) = self.body else {
            return Vec::new();
        };
        let mut out = self.report_input();
        out.extend(match self.riding {
            Some(riding) => self.ride(riding, body), // boats (73)
            None => self.move_body(body),
        });
        out
    }

    /// The keys, when they differ from the last report: vanilla's `LocalPlayer.tick` sends
    /// `player_input` after the body's tick and before its position whenever the pressed keys
    /// are not the last ones sent. This is the only way a server learns the bot sneaks: its
    /// shift key spares it on magma (`MagmaBlock.stepOn`) and gives it the crouching pose.
    fn report_input(&mut self) -> Vec<Effect> {
        let flags = Self::input_flags(&self.controls);
        if flags == self.sent_input {
            return Vec::new();
        }
        self.sent_input = flags;
        vec![Effect::Send(C2s::PlayerInput { flags })]
    }

    /// The sprint, when the body's differs from the last report: vanilla's
    /// `LocalPlayer.sendPosition` begins with `sendIsSprintingIfNeeded`, which sends
    /// `player_command` START_SPRINTING or STOP_SPRINTING when `isSprinting()` is not
    /// `wasSprinting`, after the tick's movement and before the move packet. The server sets the
    /// player's sprint flag, and the sprint modifier on its speed, only from this
    /// (`handlePlayerCommand`); `observe` tells each report as `Fact::Sprint`. With no entity id
    /// (before the play login) nothing can be sent, and nothing is marked sent.
    fn report_sprint(&mut self, sprinting: bool) -> Vec<Effect> {
        if sprinting == self.sent_sprinting {
            return Vec::new();
        }
        let Some(entity) = self.player.entity_id else {
            return Vec::new();
        };
        self.sent_sprinting = sprinting;
        let action = if sprinting {
            PlayerCommandAction::StartSprinting
        } else {
            PlayerCommandAction::StopSprinting
        };
        vec![Effect::Send(C2s::PlayerCommand {
            entity,
            action,
            data: 0,
        })]
    }

    // >>> boats (73)
    /// A tick in a boat, as the client sends it: the paddles, then the look, then the boat's
    /// pose (`AbstractBoat.tick`, `LocalPlayer.tick`). The rider follows the hull.
    fn ride(&mut self, riding: Riding, body: Body) -> Vec<Effect> {
        let Riding { vehicle, boat } = riding;
        let [x, y, z] = boat.pos;
        if !self
            .columns
            .contains_key(&BlockPos::containing(x, y, z).chunk())
        {
            return Vec::new();
        }
        let keys = Keys {
            left: self.controls.left,
            right: self.controls.right,
            forward: self.controls.forward,
            back: self.controls.back,
        };
        let solid = |x, y, z| self.solid(x, y, z);
        let fluid = |x, y, z| self.fluid(x, y, z);
        let friction = |x, y, z| self.friction(x, y, z);
        let moved = boat::tick(&solid, &fluid, &friction, &boat, keys);
        self.riding = Some(Riding {
            vehicle,
            boat: moved,
        });
        let [x, y, z] = moved.pos;
        if let Some(e) = self.entities.get_mut(&vehicle) {
            e.pos = moved.pos;
            e.yaw = Some(moved.yaw);
        }
        let feet = [x, y + RIDER_RISE, z];
        self.body = Some(Body {
            pos: feet,
            vel: [0.0; 3],
            on_ground: false,
            fall_distance: 0.0,
            in_water: false,
            eye_in_water: false,
            ..body
        });
        self.player.pos = Some(feet);
        self.sent_pos = Some(feet);
        self.sent_tick = self.ticks;
        #[allow(clippy::cast_possible_truncation)]
        let look = (
            self.controls.yaw as f32,
            self.controls.pitch.unwrap_or(self.player.pitch),
        );
        self.player.yaw = look.0;
        self.player.pitch = look.1;
        self.sent_look = Some(look);
        let (left, right) = keys.paddles();
        vec![
            Effect::Send(C2s::PaddleBoat { left, right }),
            Effect::Send(C2s::MovePlayerRot {
                yaw: look.0,
                pitch: look.1,
                flags: 0,
            }),
            Effect::Send(C2s::MoveVehicle {
                x,
                y,
                z,
                yaw: moved.yaw,
                pitch: 0.0,
                on_ground: moved.on_ground,
            }),
        ]
    }

    /// #175: a rider sits on its mount. The server sends no position for a passenger (the jar:
    /// `ServerEntity.sendChanges` sends a passenger's rotation only; the client places it with
    /// `Entity.positionRider`), so a spider jockey's skeleton kept the spot it spawned at while
    /// the spider walked. In race 48301435000 (main 52170ebc), rs-l00-b00 and rs-l00-b01 were
    /// shot dead by Skeleton 1960 riding Spider 1959. The defend saw only the spider at 3.9, and
    /// `plan::defend::under_fire` found no shooter near. Each rider other than the bot is put at
    /// the mount's feet plus `rider_height`, seen when the mount is.
    fn ride_along(&mut self, vehicle: i32) {
        let me = self.player.entity_id;
        let Some(v) = self.entities.get(&vehicle) else {
            return;
        };
        if v.passengers.is_empty() {
            return;
        }
        let at = [v.pos[0], v.pos[1] + rider_height(v.kind), v.pos[2]];
        let (seen, riders) = (v.last_seen, v.passengers.clone());
        for r in riders {
            if Some(r) == me {
                continue;
            }
            if let Some(e) = self.entities.get_mut(&r) {
                e.pos = at;
                e.last_seen = e.last_seen.max(seen);
            }
        }
    }

    /// What rides `vehicle` now, where it is or was the bot's boat: the bot boards as the first
    /// passenger (the one who controls it), and leaves when it is not one.
    fn seat(&mut self, vehicle: i32, passengers: &[i32]) {
        let me = self.player.entity_id;
        if me.is_some() && passengers.first().copied() == me {
            if let Some(e) = self.entities.get(&vehicle)
                && is_boat(e.kind)
                && self.riding.is_none_or(|r| r.vehicle != vehicle)
            {
                let yaw = e.yaw.unwrap_or(self.player.yaw);
                self.riding = Some(Riding {
                    vehicle,
                    boat: Boat::at(e.pos, yaw),
                });
                self.boarded += 1;
            }
        } else if self.riding.is_some_and(|r| r.vehicle == vehicle) {
            self.riding = None;
        }
    }

    /// The friction under a hull; `None` for a lily pad, which `getGroundFriction` skips.
    pub fn friction(&self, x: i32, y: i32, z: i32) -> Option<f32> {
        let block = self
            .state_at(BlockPos::new(x, y, z))
            .and_then(data::block_of_state);
        match block {
            Some(BlockKind::LilyPad) => None,
            Some(b) => Some(movement(b).friction),
            None => Some(data::types::Movement::DEFAULT.friction),
        }
    }
    // <<< boats

    fn move_body(&mut self, body: Body) -> Vec<Effect> {
        let at = BlockPos::containing(body.pos[0], body.pos[1], body.pos[2]).chunk();
        if !self.columns.contains_key(&at) {
            // >>> E3 (issue 20e): a look asked for goes out though the ground is not loaded yet.
            // The server judges an enderman's stare by the look it holds, and after a teleport
            // that is the one it set (pitch 0 on arriving in the End) until a look packet comes;
            // with no column under the feet none was sent (E5's race 45913296602 lane 1: an
            // enderman angered at tick 60 of the arrival, the bot killed fighting it).
            if let Some(pitch) = self.controls.pitch {
                #[allow(clippy::cast_possible_truncation)]
                let look = (self.controls.yaw as f32, pitch);
                if self.sent_look != Some(look) {
                    self.sent_look = Some(look);
                    self.sent_pos = Some(body.pos);
                    self.sent_tick = self.ticks;
                    self.player.yaw = look.0;
                    self.player.pitch = look.1;
                    let [x, y, z] = body.pos;
                    return vec![Effect::Send(C2s::MovePlayerPosRot {
                        x,
                        y,
                        z,
                        yaw: look.0,
                        pitch: look.1,
                        flags: u8::from(body.on_ground),
                    })];
                }
            }
            // <<< E3
            // No physics without the ground, but still the once-a-second status: the server
            // re-centres a player's chunks only when the client reports a move (handleMovePlayer
            // calls ServerChunkCache.move), so a teleport far from the loaded columns would
            // otherwise wait forever on chunks that wait on a move (found by the parity table).
            if self.ticks - self.sent_tick >= STATUS_ONLY_EVERY {
                self.sent_tick = self.ticks;
                return vec![Effect::Send(C2s::MovePlayerStatusOnly { flags: 0 })];
            }
            return Vec::new();
        }
        let solid = |x, y, z| self.solid(x, y, z);
        let fluid = |x, y, z| self.fluid(x, y, z);
        let surface = |x, y, z| self.surface(x, y, z);
        // The food the server last told decides whether the sprint goes on (food 6 or less stops
        // it, `LocalPlayer.aiStep`); before the first `set_health` it is unknown and lets it.
        let moved = physics::step_fed(
            &solid,
            &fluid,
            &surface,
            &body,
            &self.controls,
            self.player.food,
        );
        self.body = Some(moved);
        self.player.pos = Some(moved.pos);
        let mut out = self.report_sprint(moved.sprinting);
        // Physics and the movement packets use the controls' yaw; the pitch is the controls' when
        // set (a bucket aimed, issue 14a), else the server's look is kept.
        #[allow(clippy::cast_possible_truncation)]
        let look = (
            self.controls.yaw as f32,
            self.controls.pitch.unwrap_or(self.player.pitch),
        );
        self.player.yaw = look.0;
        self.player.pitch = look.1;
        let flags = u8::from(moved.on_ground) | (u8::from(moved.horizontal_collision) << 1);
        if self.sent_pos != Some(moved.pos) || self.sent_look != Some(look) {
            self.sent_pos = Some(moved.pos);
            self.sent_look = Some(look);
            self.sent_tick = self.ticks;
            let [x, y, z] = moved.pos;
            out.push(Effect::Send(C2s::MovePlayerPosRot {
                x,
                y,
                z,
                yaw: look.0,
                pitch: look.1,
                flags,
            }));
        } else if self.ticks - self.sent_tick >= STATUS_ONLY_EVERY {
            self.sent_tick = self.ticks;
            out.push(Effect::Send(C2s::MovePlayerStatusOnly { flags }));
        }
        out
    }

    fn enter(&mut self, type_id: i32, name: &str) {
        let same = self.dimension.as_ref().is_some_and(|d| d.name == name);
        if !same {
            // Chunks and entities belong to a dimension: none of the old ones are here. Memory
            // keeps everything, by dimension.
            self.columns.clear();
            self.overlay.clear();
            self.entities.clear();
            self.body = None;
            self.riding = None; // boats (73)
        }
        self.dimension = Some(Dimension::new(type_id, name));
    }

    /// Set an entity's absolute position (relative flags as `player_position`'s: bit 0 x, 1 y,
    /// 2 z); an unknown id is counted, not invented.
    fn place_entity(&mut self, id: i32, [x, y, z]: [f64; 3], flags: u32, sync: bool) {
        let tick = self.session.server_ticks;
        let now = self.ticks;
        let Some(e) = self.entities.get_mut(&id) else {
            self.unknown_entity_updates += 1;
            return;
        };
        let rel = |bit: u32| flags & (1 << bit) != 0;
        let pos = [
            if rel(0) { e.pos[0] + x } else { x },
            if rel(1) { e.pos[1] + y } else { y },
            if rel(2) { e.pos[2] + z } else { z },
        ];
        if pos.iter().all(|v| v.is_finite()) {
            e.pos = pos;
            // A sync is an observed position like a move (issue 76: one comes on an on-ground
            // change); a teleport starts the history again.
            if sync {
                e.sample_move(now);
            } else {
                e.sample_reset(now);
            }
        }
        e.last_seen = tick;
    }

    /// Record the block at `pos` in memory if it is watched (or already on record) and has an
    /// exposed face now: the only way a sighting is made (no X-ray, memory's `Seen`). A biome
    /// sign with an exposed face is kept in memory's sign record too (issue 17b).
    fn observe(&mut self, pos: BlockPos) {
        // >>> seen (gen)
        self.observe_with(pos, None);
    }

    /// `observe`, with the source already known (a look round's ray), or judged here when
    /// `None` (`seen_by`).
    fn observe_with(&mut self, pos: BlockPos, known: Option<memory::sight::Source>) {
        // <<< seen (gen)
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let Some(state) = self.state_at(pos) else {
            return;
        };
        let cell = (pos.x, pos.y, pos.z);
        self.memory
            .forget_sign(&dim, cell, data::block_of_state(state));
        // >>> structures (84): a marker the cell no longer holds leaves the record.
        self.memory
            .forget_marker(&dim, cell, data::block_of_state(state));
        // <<< structures (84)
        let sign = memory::is_sign(state);
        let watched = memory::watched_in(&dim, state) || self.memory.on_record(&dim, cell);
        // >>> structures (84): a structure's marker (planks only with water on a face), judged as a
        // sign is: a marker-only cell pends on the signs' list (`of` below), whose look round
        // only judges the cell again through here. The kind first: no other cell reads its
        // neighbours before the early return.
        let maybe_marker = memory::structures::is_marker(&dim, state);
        if !sign && !watched && !maybe_marker {
            return;
        }
        // <<< structures (84)
        let neighbours =
            memory::neighbours(cell).map(|(x, y, z)| self.state_at(BlockPos::new(x, y, z)));
        // >>> structures (84)
        let marker = maybe_marker && memory::structures::wants(&dim, state, &neighbours);
        if !sign && !watched && !marker {
            return;
        }
        // <<< structures (84)
        // >>> seen (gen): exposed means seen (brain/ruststeve/decisions/strict-no-xray.md). A
        // face no source sees now waits on the pending list for a look round's ray.
        let face = neighbours.iter().any(|n| memory::sight::open(*n));
        let by = if face {
            known.or_else(|| self.seen_by(cell, true))
        } else {
            None
        };
        let of = if watched {
            memory::sight::Pending::Watched
        } else {
            memory::sight::Pending::Sign
        };
        self.pend(cell, face && by.is_none(), of);
        // <<< seen (gen)
        if let Some(seen) = Seen::check(&dim, cell, state, neighbours, by) {
            if sign {
                self.memory.record_sign(&seen);
            }
            // >>> structures (84)
            if marker {
                self.memory
                    .record_marker(&seen, neighbours, self.session.server_ticks);
            }
            // <<< structures (84)
            if watched {
                self.memory.record(seen, self.session.server_ticks);
            }
        }
    }

    // >>> seen (gen): the seen rule's judgement and the look round (gen-xray,
    // brain/ruststeve/decisions/strict-no-xray.md).
    /// The body's eye, and the feet's and the eye's cells (the flood's goals).
    /// A body past the world's bounds (`memory::sight::in_bounds`) has no eye.
    fn sight_eye(&self) -> Option<([f64; 3], [memory::Cell; 2])> {
        let b = self.body?;
        let eye = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
        if !memory::sight::in_bounds(eye) {
            return None;
        }
        Some((
            eye,
            [memory::sight::cell_of(b.pos), memory::sight::cell_of(eye)],
        ))
    }

    /// The pending list of a kind of cell.
    fn pending_of(
        &mut self,
        of: memory::sight::Pending,
    ) -> &mut BTreeMap<(i32, i32), std::collections::BTreeSet<memory::Cell>> {
        match of {
            memory::sight::Pending::Watched => &mut self.sight_pending,
            memory::sight::Pending::Source => &mut self.sight_pending_sources,
            memory::sight::Pending::Sign => &mut self.sight_pending_signs,
        }
    }

    /// A cell with a face no source sees now goes on its kind's pending list (`waiting`), at
    /// most `Pending::per_column` a column. One seen, or with no face, comes off every list.
    fn pend(&mut self, cell: memory::Cell, waiting: bool, of: memory::sight::Pending) {
        let key = (cell.0 >> 4, cell.2 >> 4);
        if waiting {
            let cap = of.per_column();
            let set = self.pending_of(of).entry(key).or_default();
            if set.len() < cap {
                set.insert(cell);
            }
            return;
        }
        for list in [
            &mut self.sight_pending,
            &mut self.sight_pending_sources,
            &mut self.sight_pending_signs,
        ] {
            if let Some(set) = list.get_mut(&key) {
                set.remove(&cell);
                if set.is_empty() {
                    list.remove(&key);
                }
            }
        }
    }

    /// One pending list judged again, at most `Pending::per_look`: the nearest half, and a window
    /// of the rest that turns a look (`sight_looks`), so faces near the eye that no source will
    /// see (a pillar's far side) never starve a far one that a ray reaches (a spawner on the
    /// deck, probe 46197202457). The nearest `Pending::floods` take the near flood too; a column
    /// gone drops its own.
    fn rejudge(&mut self, of: memory::sight::Pending, from: memory::Cell) {
        use memory::sight;
        let loaded: std::collections::BTreeSet<(i32, i32)> =
            self.columns.keys().map(|c| (c.x, c.z)).collect();
        let list = self.pending_of(of);
        list.retain(|k, _| loaded.contains(k));
        let mut due: Vec<(i64, memory::Cell)> = list
            .values()
            .flatten()
            .map(|c| (sight::taxicab(from, *c), *c))
            .collect();
        due.sort_unstable();
        let near = of.per_look() / 2;
        let rest = due.split_off(near.min(due.len()));
        if !rest.is_empty() {
            let window = of.per_look() - near;
            let turns = u64::try_from(rest.len().div_ceil(window.max(1))).unwrap_or(1);
            let start = usize::try_from(self.sight_looks % turns.max(1)).unwrap_or(0) * window;
            due.extend(rest.into_iter().skip(start).take(window));
        }
        for (i, (_, c)) in due.into_iter().enumerate() {
            self.sight_rays_spent = 0;
            if let Some(by) = self.seen_by(c, i < of.floods()) {
                self.observe_with(BlockPos::new(c.0, c.1, c.2), Some(by));
                self.observe_source_with(BlockPos::new(c.0, c.1, c.2), Some(by));
                // Seen: nothing more to wait for, whatever the cell holds now.
                self.pend(c, false, of);
            }
        }
        self.sight_rays_spent = 0;
    }

    /// Which source sees `cell` now (`memory::sight::admit`): the trail always; a ray and, within
    /// `FLOOD_NEAR` of the eye, the flood only while this tick's rays last (`LOAD_RAYS`): past
    /// them a cell waits for a look round. With no body there is no eye: the trail only.
    fn seen_by(&mut self, cell: memory::Cell, flood: bool) -> Option<memory::sight::Source> {
        use memory::sight;
        let dim = self.dimension.as_ref().map(|d| d.name.clone())?;
        let live = self.sight_rays_spent < sight::LOAD_RAYS;
        let (eye, goals, rays) = match self.sight_eye() {
            Some((eye, goals)) => (eye, goals, live),
            None => ([0.0; 3], [cell; 2], false),
        };
        let near = sight::taxicab(goals[1], cell) <= i64::from(sight::FLOOD_NEAR);
        let by = {
            let at = |c: memory::Cell| self.state_at(BlockPos::new(c.0, c.1, c.2));
            let e = sight::Eye {
                at: &at,
                eye,
                goals,
                trail: self.memory.trail(),
                dimension: &dim,
                rays,
                flood: flood && rays && near,
            };
            sight::admit(&e, cell)
        };
        if rays {
            self.sight_rays_spent += sight::RAYS;
        }
        by
    }

    /// The hook in `step`: each tick the tick's rays are renewed and the cells the body stands in
    /// and beside go on the trail (`walk`), and every `LOOK_EVERY` ticks the bot looks round
    /// (`look_round`); a teleport (the server placing the body: arrival, a portal) is a look round
    /// at once.
    fn seen_hook(&mut self, e: &Event) {
        match e {
            Event::Tick { .. } => {
                self.sight_rays_spent = 0;
                if self.ticks.is_multiple_of(memory::sight::LOOK_EVERY) {
                    self.look_round();
                } else {
                    self.walk();
                }
            }
            Event::Packet(S2c::PlayerPosition { .. }) => self.look_round(),
            Event::Packet(_) | Event::Controls(_) | Event::Act(_) => {}
        }
    }

    /// The cells the body stands in and beside put on the trail (`Trail::walk`), each new one
    /// observed (seen walked).
    fn walk(&mut self) {
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let Some((_, goals)) = self.sight_eye() else {
            return;
        };
        let new = self.memory.trail_mut().walk(&dim, goals[0]);
        for c in new {
            self.observe(BlockPos::new(c.0, c.1, c.2));
            self.observe_source(BlockPos::new(c.0, c.1, c.2));
        }
    }

    /// A look round, now: the walk (`walk`), a fan of `FAN` rays out to `RANGE` (turned by the
    /// tick, each look between the last's), a ray to every cell within `NEAR` of the eye with an
    /// open face, and the pending faces judged again, nearest first. Each cell a ray stops on goes
    /// on the trail and is observed as seen by a ray; each fluid source a ray passed, too.
    pub fn look_round(&mut self) {
        use memory::sight;
        self.sight_rays_spent = 0;
        self.sight_looks = self.sight_looks.wrapping_add(1);
        self.walk();
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let Some((eye, goals)) = self.sight_eye() else {
            return;
        };
        let (hits, wet) = {
            let at = |c: memory::Cell| self.state_at(BlockPos::new(c.0, c.1, c.2));
            let mut hits: std::collections::BTreeSet<memory::Cell> =
                std::collections::BTreeSet::new();
            let mut wet: std::collections::BTreeSet<memory::Cell> =
                std::collections::BTreeSet::new();
            for d in sight::fan(sight::FAN, self.ticks / sight::LOOK_EVERY) {
                let (passed, hit) = sight::cast(&at, eye, d);
                wet.extend(
                    passed
                        .into_iter()
                        .filter(|c| at(*c).is_some_and(memory::fluid_source)),
                );
                // Lava stops sight: the source a ray stops on is a source seen, not a block.
                match hit {
                    Some(c) if at(c).is_some_and(memory::fluid_source) => {
                        wet.insert(c);
                    }
                    Some(c) => {
                        hits.insert(c);
                    }
                    None => {}
                }
            }
            let (ex, ey, ez) = goals[1];
            let span = |v: i32| v.saturating_sub(sight::NEAR)..=v.saturating_add(sight::NEAR);
            for x in span(ex) {
                for y in span(ey) {
                    for z in span(ez) {
                        let c = (x, y, z);
                        let s = at(c);
                        if s.is_none() {
                            continue;
                        }
                        if sight::passes(s) {
                            if s.is_some_and(memory::fluid_source) && sight::ray(&at, eye, c) {
                                wet.insert(c);
                            }
                            continue;
                        }
                        if !memory::neighbours(c).iter().any(|n| sight::passes(at(*n))) {
                            continue;
                        }
                        if sight::ray(&at, eye, c) || sight::face_ray(&at, eye, c, sight::RAYS) {
                            // A lava source's face in sight is a source seen.
                            if s.is_some_and(memory::fluid_source) {
                                wet.insert(c);
                            } else {
                                hits.insert(c);
                            }
                        }
                    }
                }
            }
            (hits, wet)
        };
        for c in hits {
            self.memory.trail_mut().ray_hit(&dim, c);
            self.observe_with(BlockPos::new(c.0, c.1, c.2), Some(sight::Source::Ray));
        }
        for c in wet {
            self.observe_source_with(BlockPos::new(c.0, c.1, c.2), Some(sight::Source::Ray));
        }
        // The pending faces, nearest first: the watched cells' and sources', then the signs'.
        for of in [
            sight::Pending::Watched,
            sight::Pending::Source,
            sight::Pending::Sign,
        ] {
            self.rejudge(of, goals[1]);
        }
    }
    // <<< seen (gen)

    /// A column's biome signs with an exposed face (issue 17b), sections tested by palette
    /// first; a sign whose record in the column is full (`memory::SIGNS_KEPT`) is skipped, so a
    /// soul sand valley column costs a palette test and a few hundred face checks. Neighbours
    /// inside the section are read from it directly.
    fn observe_column_signs(&mut self, at: ChunkPos, column: &Arc<protocol::chunk::Column>) {
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let kinds = memory::SIGN_KINDS;
        let ix = |k: data::BlockKind| kinds.iter().position(|x| *x == k).unwrap_or(0);
        let mut full = kinds.map(|k| self.memory.signs_full(&dim, at.x, at.z, k));
        let (bx, bz) = (at.x * 16, at.z * 16);
        for (si, section) in column.sections.iter().enumerate() {
            if full.iter().all(|f| *f) {
                return;
            }
            if !section.blocks.may_contain(memory::is_sign) {
                continue;
            }
            let by = column.min_y + 16 * si as i32;
            for i in 0..4096usize {
                let Some(state) = section.blocks.get(i) else {
                    continue;
                };
                let Some(kind) =
                    data::block_of_state(state).filter(|k| memory::sign_of(*k).is_some())
                else {
                    continue;
                };
                if full[ix(kind)] {
                    continue;
                }
                let (lx, lz, ly) = ((i & 15) as i32, ((i >> 4) & 15) as i32, (i >> 8) as i32);
                let cell = (bx + lx, by + ly, bz + lz);
                let neighbours = memory::neighbours(cell).map(|(x, y, z)| {
                    let (nx, ny, nz) = (x - bx, y - by, z - bz);
                    if (0..16).contains(&nx) && (0..16).contains(&ny) && (0..16).contains(&nz) {
                        section.blocks.get(protocol::chunk::block_index(nx, ny, nz))
                    } else {
                        self.state_at(BlockPos::new(x, y, z))
                    }
                });
                // >>> seen (gen)
                if !neighbours.iter().any(|n| memory::sight::open(*n)) {
                    continue;
                }
                let by = self.seen_by(cell, true);
                self.pend(cell, by.is_none(), memory::sight::Pending::Sign);
                // <<< seen (gen)
                if let Some(seen) = Seen::check(&dim, cell, state, neighbours, by)
                    && self.memory.record_sign(&seen)
                {
                    full[ix(kind)] = self.memory.signs_full(&dim, at.x, at.z, kind);
                }
            }
        }
    }

    /// A changed cell and its six neighbours: a change can expose a neighbour.
    fn observe_around(&mut self, pos: BlockPos) {
        self.observe(pos);
        self.observe_source(pos);
        for (x, y, z) in memory::neighbours((pos.x, pos.y, pos.z)) {
            self.observe(BlockPos::new(x, y, z));
            self.observe_source(BlockPos::new(x, y, z));
        }
    }

    /// Keep or forget a fluid source at `pos` in memory's pools (issue 14b): kept only when
    /// `SeenSource::check` finds it exposed; a cell that holds no source now is forgotten.
    fn observe_source(&mut self, pos: BlockPos) {
        // >>> seen (gen)
        self.observe_source_with(pos, None);
    }

    /// `observe_source`, with the source already known or judged here (`seen_by`).
    fn observe_source_with(&mut self, pos: BlockPos, known: Option<memory::sight::Source>) {
        // <<< seen (gen)
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let Some(state) = self.state_at(pos) else {
            return;
        };
        let cell = (pos.x, pos.y, pos.z);
        if !memory::fluid_source(state) {
            self.memory.forget_source(&dim, cell);
            return;
        }
        let neighbours =
            memory::neighbours(cell).map(|(x, y, z)| self.state_at(BlockPos::new(x, y, z)));
        // >>> seen (gen)
        // Only a source memory would keep is judged and waits (`memory::source_exposed`). Water
        // and lava are open cells, so before this every cell inside a river's or a lava lake's
        // body waited for ever, and a look's share of the list (`Pending::per_look`) went to
        // them instead of the surface lava in sight (docs/problems/lean-gate.md, wall 10).
        let face = memory::source_exposed(state, neighbours);
        let by = if face {
            known.or_else(|| self.seen_by(cell, true))
        } else {
            None
        };
        self.pend(cell, face && by.is_none(), memory::sight::Pending::Source);
        // <<< seen (gen)
        if let Some(seen) = memory::SeenSource::check(&dim, cell, state, neighbours, by) {
            self.memory.record_source(seen);
        }
    }

    /// A column's fluid sources, top section first so a lake's surface fills its pool before
    /// the water under it is read; a pool full stops the scan (issue 14b).
    fn observe_column_sources(&mut self, at: ChunkPos, column: &Arc<protocol::chunk::Column>) {
        let (bx, bz) = (at.x * 16, at.z * 16);
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        for (si, section) in column.sections.iter().enumerate().rev() {
            if !section.blocks.may_contain(memory::fluid_source) {
                continue;
            }
            let by = column.min_y + 16 * si as i32;
            for i in (0..4096usize).rev() {
                let Some(fluid) = section.blocks.get(i).and_then(memory::Memory::source_fluid)
                else {
                    continue;
                };
                if self.memory.pool_full(&dim, at.x, at.z, fluid) {
                    continue;
                }
                {
                    let (lx, lz, ly) = ((i & 15) as i32, ((i >> 4) & 15) as i32, (i >> 8) as i32);
                    self.observe_source(BlockPos::new(bx + lx, by + ly, bz + lz));
                }
            }
        }
    }

    /// A column just arrived: its watched cells (sections tested by palette before any scan),
    /// the positions already on record in it, and the edge cells of loaded neighbouring columns,
    /// whose faces towards this column could not be judged before it loaded.
    fn observe_column(&mut self, at: ChunkPos) {
        let Some(column) = self.columns.get(&at).map(Arc::clone) else {
            return;
        };
        self.observe_column_sources(at, &column);
        self.observe_column_signs(at, &column);
        let (bx, bz) = (at.x * 16, at.z * 16);
        let mut cells = Vec::new();
        // >>> E1 (issue 20b): the End's kinds are watched in the End only.
        let here = self
            .dimension
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default();
        let watched = |s: u32| memory::watched_in(&here, s);
        // <<< E1
        for (si, section) in column.sections.iter().enumerate() {
            if !section.blocks.may_contain(watched) {
                continue;
            }
            let by = column.min_y + 16 * si as i32;
            for i in 0..4096usize {
                if section.blocks.get(i).is_some_and(watched) {
                    let (lx, lz, ly) = ((i & 15) as i32, ((i >> 4) & 15) as i32, (i >> 8) as i32);
                    cells.push(BlockPos::new(bx + lx, by + ly, bz + lz));
                }
            }
        }
        if let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) {
            cells.extend(
                self.memory
                    .in_column(&dim, at.x, at.z)
                    .iter()
                    .map(|s| BlockPos::new(s.pos.0, s.pos.1, s.pos.2)),
            );
            // Neighbouring columns' edge cells that face this one.
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let n = ChunkPos {
                    x: at.x + dx,
                    z: at.z + dz,
                };
                let Some(nc) = self.columns.get(&n).map(Arc::clone) else {
                    continue;
                };
                // The neighbour's face towards us: its local x (or z) 15 when it lies below us
                // on that axis, 0 when above.
                let edge = |d: i32| if d < 0 { 15 } else { 0 };
                for (si, section) in nc.sections.iter().enumerate() {
                    if !section.blocks.may_contain(watched) {
                        continue;
                    }
                    let by = nc.min_y + 16 * si as i32;
                    for a in 0..16 {
                        for ly in 0..16 {
                            let (lx, lz) = if dx != 0 {
                                (edge(dx), a)
                            } else {
                                (a, edge(dz))
                            };
                            let i = protocol::chunk::block_index(lx, ly, lz);
                            if section.blocks.get(i).is_some_and(watched) {
                                cells.push(BlockPos::new(n.x * 16 + lx, by + ly, n.z * 16 + lz));
                            }
                        }
                    }
                }
            }
        }
        for c in cells {
            self.observe(c);
        }
        // >>> structures (84): markers after the column's ores, so they never take the load's
        // rays first (`memory::structures::MARKER_RAYS_LEFT`).
        self.observe_column_markers(at, &column);
        // <<< structures (84)
    }

    fn set_block(&mut self, (x, y, z): (i32, i32, i32), state: u32) {
        let pos = BlockPos::new(x, y, z);
        self.overlay
            .entry(pos.chunk())
            .or_default()
            .insert(pos, state);
    }

    /// An act's packets, remembering what was sent.
    fn act(&mut self, a: Act) -> Vec<Effect> {
        match a {
            Act::Dig { step, pos, face } => {
                self.sequence_sent += 1;
                vec![Effect::Send(C2s::PlayerAction {
                    status: step.status(),
                    pos: (pos.x, pos.y, pos.z),
                    face,
                    sequence: self.sequence_sent,
                })]
            }
            Act::Hold { slot } => {
                self.held = slot.min(8);
                vec![Effect::Send(C2s::SetCarriedItem {
                    slot: i16::from(self.held),
                })]
            }
            Act::Click { slot, button, mode } => {
                let (window, state_id) = self.current_window();
                self.click = Some(PendingClick {
                    window,
                    slot,
                    state_id,
                    at_tick: self.ticks,
                });
                self.clicks_sent += 1;
                // The click claims an empty cursor, and the server sends the cursor only when it
                // differs from the claim (`setRemoteCarried`, then `broadcastChanges`): so the
                // cursor is forgotten here and a `set_cursor_item` restores it when it holds
                // something (clojurecraft's `click` does the same).
                self.inventory.carried = None;
                self.inventory.carried_potion = None;
                vec![Effect::Send(C2s::ContainerClick {
                    window,
                    state_id,
                    slot,
                    button,
                    mode,
                })]
            }
            Act::CloseWindow => {
                // The client closes at once; the server sends nothing back.
                let (window, _) = self.current_window();
                self.closed_window = self.window.take();
                self.click = None;
                vec![Effect::Send(C2s::ContainerClose { window })]
            }
            Act::Attack { entity } => {
                if let Some(e) = self.entities.get_mut(&entity) {
                    e.struck = true;
                }
                // >>> E1 (issue 20b)
                self.attacks_sent += 1;
                self.last_attack = Some((self.session.server_ticks, entity));
                // <<< E1
                vec![Effect::Send(C2s::Attack { entity })]
            }
            Act::Respawn => {
                self.death = None;
                self.body = None;
                self.riding = None; // boats (73)
                vec![Effect::Send(C2s::ClientCommand { action: 0 })]
            }
            Act::UseItem => {
                self.sequence_sent += 1;
                // >>> food (78)
                self.rod_used();
                // <<< food (78)
                // The server snaps the player to this rotation before the use
                // (`handleUseItem`): a bucket goes along it, so it carries the look's pitch
                // (issue 14a parity found every real bucket use level at pitch 0).
                vec![Effect::Send(C2s::UseItem {
                    hand: 0,
                    sequence: self.sequence_sent,
                    yaw: self.controls.yaw as f32,
                    pitch: self.controls.pitch.unwrap_or(self.player.pitch),
                })]
            }
            // >>> beds (79)
            Act::LeaveBed => match self.player.entity_id {
                Some(entity) => vec![Effect::Send(C2s::PlayerCommand {
                    entity,
                    action: PlayerCommandAction::StopSleeping,
                    data: 0,
                })],
                None => Vec::new(),
            },
            // <<< beds (79)
            Act::UseOffHand => {
                self.sequence_sent += 1;
                vec![Effect::Send(C2s::UseItem {
                    hand: 1,
                    sequence: self.sequence_sent,
                    yaw: self.controls.yaw as f32,
                    pitch: self.controls.pitch.unwrap_or(self.player.pitch),
                })]
            }
            // >>> barter (82)
            Act::DropOne => {
                self.drops_sent += 1;
                // The client's own prediction, as the vanilla client's `removeFromSelected`: the
                // server sends no slot update for a drop (race 47027211959 lane 0: two ingots
                // thrown, the item entities spawned, no `container_set_slot`; the model held 3
                // and the give read every throw as not taken).
                let slot = 36 + i16::from(self.held);
                if let Some((_, n)) = self.inventory.slots.get_mut(&slot) {
                    *n -= 1;
                    if *n <= 0 {
                        self.inventory.slots.remove(&slot);
                        self.inventory.wear.remove(&slot);
                        self.inventory.potions.remove(&slot);
                    }
                }
                vec![Effect::Send(C2s::PlayerAction {
                    status: 4,
                    pos: (0, 0, 0),
                    face: 0,
                    sequence: 0,
                })]
            }
            Act::Interact { entity } => {
                self.interacts_sent += 1;
                // The hit point on the entity, from its position: the middle of an adult
                // piglin's 1.95 height. `Mob.mobInteract` never reads it.
                vec![Effect::Send(C2s::Interact {
                    entity,
                    hand: 0,
                    location: [0.0, 0.975, 0.0],
                    sneak: false,
                })]
            }
            // <<< barter
            Act::ReleaseUse => vec![Effect::Send(C2s::PlayerAction {
                status: 5,
                pos: (0, 0, 0),
                face: 0,
                sequence: 0,
            })],
            Act::UseOn { pos, face } => {
                self.used_on = Some(pos);
                self.sequence_sent += 1;
                // The cursor at the middle of the face clicked.
                let cursor = match face {
                    0 => [0.5, 0.0, 0.5],
                    1 => [0.5, 1.0, 0.5],
                    2 => [0.5, 0.5, 0.0],
                    3 => [0.5, 0.5, 1.0],
                    4 => [0.0, 0.5, 0.5],
                    _ => [1.0, 0.5, 0.5],
                };
                vec![Effect::Send(C2s::UseItemOn {
                    hand: 0,
                    pos: (pos.x, pos.y, pos.z),
                    face: i32::from(face),
                    cursor,
                    inside: false,
                    sequence: self.sequence_sent,
                })]
            }
            Act::Swing => vec![Effect::Send(C2s::Swing { hand: 0 })],
            Act::Resync => {
                let (window, state_id) = self.current_window();
                self.click = Some(PendingClick {
                    window,
                    slot: -1,
                    state_id,
                    at_tick: self.ticks,
                });
                vec![Effect::Send(C2s::ContainerClick {
                    window,
                    state_id: -1,
                    slot: -1,
                    button: 0,
                    mode: 0,
                })]
            }
        }
    }

    /// The open window's id and last state id, or window 0's.
    fn current_window(&self) -> (i32, i32) {
        self.window
            .as_ref()
            .map_or((0, self.inventory.state_id), |w| (w.id, w.state_id))
    }

    /// An open chest's window (`generic_9x3`, or `generic_9x6` for a double chest) told memory
    /// what it shows (issue 77, brain/ruststeve/design/chests.md): its own slots, all but the
    /// last 36. Memory takes them only for a chest it holds (placed or seen exposed).
    fn fold_chest(&mut self) {
        let Some(w) = self.window.as_ref() else {
            return;
        };
        let Some(pos) = w.block else {
            return;
        };
        let chest_menu = usize::try_from(w.menu)
            .ok()
            .and_then(|i| data::generated::registries::MENU.get(i))
            .is_some_and(|m| matches!(*m, "generic_9x3" | "generic_9x6"));
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        if !chest_menu || w.size <= 36 {
            return;
        }
        let own = w.size - 36;
        let stacks: Vec<(ItemKind, i32)> = w.slots.range(0..own).map(|(_, s)| *s).collect();
        let tick = self.session.server_ticks;
        self.memory
            .chest_contents(&dim, (pos.x, pos.y, pos.z), &stacks, tick);
    }

    /// The server answered the pending click: its window's state id moved.
    fn window_moved(&mut self, window: i32, state_id: i32) {
        if let Some(c) = self.click
            && c.window == window
            && c.state_id != state_id
        {
            self.click = None;
            self.clicks_answered += 1;
        }
    }

    /// A line of chat or screen text, kept with the newest `SOUNDS_KEPT`.
    fn say(&mut self, via: &str, text: &str) {
        self.chat_seen += 1;
        self.chat.push(ChatLine {
            at_tick: self.session.server_ticks,
            via: via.to_owned(),
            text: text.to_owned(),
        });
        let over = self.chat.len().saturating_sub(SOUNDS_KEPT);
        self.chat.drain(..over);
    }

    /// A sound heard, kept with the newest `SOUNDS_KEPT`.
    fn hear(&mut self, h: Heard) {
        self.sounds_heard += 1;
        self.sounds.push(h);
        let over = self.sounds.len().saturating_sub(SOUNDS_KEPT);
        self.sounds.drain(..over);
    }

    /// Counts an entity-data read that stopped early, by its serializer.
    fn count_unread(&mut self, entries: &[(u8, MetaValue)]) {
        if let Some(s) = protocol::metadata::unread(entries) {
            *self.metadata_unread.entry(s.to_owned()).or_default() += 1;
        }
    }

    fn fold(&mut self, p: &S2c) {
        match p {
            S2c::Login {
                entity_id,
                dimension_type,
                dimension,
                view_distance,
                simulation_distance,
                ..
            } => {
                self.player.entity_id = Some(*entity_id);
                self.enter(*dimension_type, dimension);
                self.simulation_distance = Some(*simulation_distance);
                self.view_radius = Some(*view_distance);
            }
            S2c::Respawn {
                dimension_type,
                dimension,
            } => {
                self.enter(*dimension_type, dimension);
                // A respawn makes the client a new player whose last sent keys are none
                // (`LocalPlayer`'s `lastSentInput` starts empty), and after a death the server's
                // new player holds no shift key: keys still held are reported again.
                self.sent_input = 0;
                // The sprint last reported is kept, unlike vanilla's new player (`wasSprinting`
                // false): a portal's respawn keeps the server's player and its sprint flag, so a
                // body that walks on after it sends the STOP. After a death the server's new
                // player is not sprinting and that STOP is harmless.
            }
            S2c::LevelChunkWithLight { x, z, column } => {
                let at = ChunkPos { x: *x, z: *z };
                self.overlay.remove(&at);
                self.columns.insert(at, Arc::clone(column));
                self.observe_column(at);
            }
            S2c::ForgetLevelChunk { x, z } => {
                let at = ChunkPos { x: *x, z: *z };
                self.overlay.remove(&at);
                self.columns.remove(&at);
            }
            S2c::BlockUpdate { pos, state } => {
                self.set_block(*pos, *state);
                self.observe_around(BlockPos::new(pos.0, pos.1, pos.2));
            }
            S2c::SectionBlocksUpdate { changes } => {
                for (pos, state) in changes {
                    self.set_block(*pos, *state);
                }
                for (pos, _) in changes {
                    self.observe_around(BlockPos::new(pos.0, pos.1, pos.2));
                }
            }
            S2c::AddEntity {
                id,
                uuid,
                kind,
                x,
                y,
                z,
                velocity: spawn,
            } => {
                if Some(*id) != self.player.entity_id && [x, y, z].iter().all(|v| v.is_finite()) {
                    let tick = self.session.server_ticks;
                    self.entities.insert(
                        *id,
                        Entity {
                            kind: EntityKind::from_id(*kind),
                            pos: [*x, *y, *z],
                            metadata: BTreeMap::new(),
                            first_seen: tick,
                            last_seen: tick,
                            dead: false,
                            struck: false,
                            uuid: Some(*uuid),
                            velocity: None,
                            statuses: Vec::new(),
                            hurts: Vec::new(),
                            head_yaw: None,
                            yaw: None,
                            equipment: BTreeMap::new(),
                            swung_at: None,
                            power: None,
                            spawn_velocity: spawn.iter().all(|v| v.is_finite()).then_some(*spawn),
                            passengers: Vec::new(),
                            effects: BTreeMap::new(),
                            attributes: BTreeMap::new(),
                            seen_vel: None,
                            seen_vel_at: None,
                            seen_from: Some((self.ticks, [*x, *y, *z])),
                            seen_track: vec![(self.ticks, [*x, *y, *z])],
                            // >>> food (78)
                            bobber: None,
                            in_love_until: None,
                            // <<< food (78)
                        },
                    );
                }
            }
            // >>> food (78)
            S2c::AddFishingHook {
                id,
                uuid,
                x,
                y,
                z,
                velocity,
                owner,
            } => {
                self.fold(&S2c::AddEntity {
                    id: *id,
                    uuid: *uuid,
                    kind: EntityKind::FishingBobber.id(),
                    x: *x,
                    y: *y,
                    z: *z,
                    velocity: *velocity,
                });
                if let Some(e) = self.entities.get_mut(id) {
                    e.bobber = Some(Bobber {
                        owner: (*owner != *id).then_some(*owner),
                        ..Bobber::default()
                    });
                }
            }
            // <<< food (78)
            S2c::RemoveEntities { ids } => {
                for id in ids {
                    if self.riding.is_some_and(|r| r.vehicle == *id) {
                        self.riding = None; // boats (73)
                    }
                    if let Some(e) = self.entities.remove(id)
                        && e.kind == EntityKind::EndCrystal
                    {
                        self.crystal_removed(e.pos);
                    }
                }
            }
            S2c::MoveEntity {
                id,
                dx,
                dy,
                dz,
                yaw,
            } => {
                let tick = self.session.server_ticks;
                let now = self.ticks;
                match self.entities.get_mut(id) {
                    Some(e) => {
                        let moved = [e.pos[0] + dx, e.pos[1] + dy, e.pos[2] + dz];
                        if moved.iter().all(|v| v.is_finite()) {
                            e.pos = moved;
                            e.sample_move(now);
                        }
                        if let Some(y) = yaw {
                            e.yaw = Some(*y);
                        }
                        e.last_seen = tick;
                    }
                    None => self.unknown_entity_updates += 1,
                }
                self.ride_along(*id); // #175
            }
            S2c::MoveEntityRot { id, yaw } => {
                let tick = self.session.server_ticks;
                match self.entities.get_mut(id) {
                    Some(e) => {
                        e.yaw = Some(*yaw);
                        e.last_seen = tick;
                    }
                    None => self.unknown_entity_updates += 1,
                }
            }
            S2c::EntityPositionSync { id, x, y, z } => {
                self.place_entity(*id, [*x, *y, *z], 0, true);
                self.ride_along(*id); // #175
            }
            S2c::TeleportEntity {
                id,
                x,
                y,
                z,
                flags,
                yaw,
            } => {
                self.place_entity(*id, [*x, *y, *z], *flags, false);
                self.ride_along(*id); // #175
                if let Some(e) = self.entities.get_mut(id)
                    && yaw.is_finite()
                {
                    // Flag bit 3: the yaw is relative (`PositionMoveRotation.calculateAbsolute`).
                    e.yaw = Some(if flags & (1 << 3) != 0 {
                        e.yaw.unwrap_or(0.0) + yaw
                    } else {
                        *yaw
                    });
                }
            }
            S2c::SetEntityData { id, entries } if Some(*id) == self.player.entity_id => {
                self.count_unread(entries);
                for (index, value) in entries {
                    match (index, value) {
                        (1, MetaValue::Int(air)) => self.player.air = Some(*air),
                        // >>> beds (79)
                        (6, MetaValue::Pose(p)) => self.player.pose = Some(*p),
                        (14, MetaValue::BlockPos(at)) => self.player.sleeping = *at,
                        // <<< beds (79)
                        (0, MetaValue::Byte(flags)) => {
                            self.player.on_fire = flags & 1 == 1;
                            self.player.sprinting = Some(flags & FLAG_SPRINTING != 0);
                        }
                        _ => {}
                    }
                }
            }
            S2c::SetEntityData { id, entries } => {
                self.count_unread(entries);
                let tick = self.session.server_ticks;
                match self.entities.get_mut(id) {
                    Some(e) => {
                        // An `Unread` entry marks where the read stopped; the value it would
                        // replace is kept rather than lost.
                        for (index, value) in entries {
                            if !matches!(value, MetaValue::Unread(_)) {
                                e.metadata.insert(*index, value.clone());
                            }
                        }
                        e.last_seen = tick;
                        // >>> food (78)
                        if let Some(b) = e.bobber.as_mut() {
                            b.read(&e.metadata);
                        }
                        // <<< food (78)
                    }
                    None => self.unknown_entity_updates += 1,
                }
            }
            S2c::ContainerSetContent {
                window,
                state_id,
                slots,
                carried,
            } => {
                if let Some(w) = self.window.as_mut().filter(|w| w.id == *window) {
                    w.state_id = *state_id;
                    w.size = i16::try_from(slots.len()).unwrap_or(0);
                    w.slots.clear();
                    w.potions.clear();
                    let mut mirror = Vec::new();
                    let mut own_cut = Vec::new();
                    for (i, s) in slots.iter().enumerate() {
                        let Ok(i) = i16::try_from(i) else { continue };
                        if let Some(stack) = Inventory::stack(*s) {
                            w.slots.insert(i, stack);
                            if let Some(p) = s.potion() {
                                w.potions.insert(i, p);
                            }
                        }
                        match w.inventory_slot(i) {
                            Some(inv) => mirror.push((inv, *s)),
                            // The window's own slot (a chest's): a cut one is counted with the
                            // inventory's, so coverage's "item slots cut short" sees it (issue 84
                            // wall 10: a ruin's chest cut at slot 18 read as 0 there).
                            None if s.truncated() => own_cut.push(*s),
                            None => {}
                        }
                    }
                    for (inv, s) in mirror {
                        self.inventory.put(inv, s);
                    }
                    for s in own_cut {
                        self.inventory.count_cut(s);
                    }
                    self.inventory.set_carried(*carried);
                    self.window_moved(*window, *state_id);
                    self.fold_chest();
                } else if *window == 0 {
                    self.window_moved(0, *state_id);
                    self.inventory.state_id = *state_id;
                    self.inventory.clear();
                    for (i, s) in slots.iter().enumerate() {
                        if let Ok(i) = i16::try_from(i) {
                            self.inventory.put(i, *s);
                        }
                    }
                    self.inventory.set_carried(*carried);
                }
            }
            S2c::ContainerSetSlot {
                window,
                state_id,
                slot,
                item,
            } => {
                if let Some(w) = self.window.as_mut().filter(|w| w.id == *window) {
                    w.state_id = *state_id;
                    match Inventory::stack(*item) {
                        Some(stack) => w.slots.insert(*slot, stack),
                        None => w.slots.remove(slot),
                    };
                    match item.potion().filter(|_| w.slots.contains_key(slot)) {
                        Some(p) => w.potions.insert(*slot, p),
                        None => w.potions.remove(slot),
                    };
                    let inv = w.inventory_slot(*slot);
                    if let Some(inv) = inv {
                        self.inventory.put(inv, *item);
                    }
                    self.window_moved(*window, *state_id);
                    self.fold_chest();
                } else if *window == 0 {
                    self.window_moved(0, *state_id);
                    self.inventory.state_id = *state_id;
                    self.inventory.put(*slot, *item);
                } else if let Some(inv) = self
                    .closed_window
                    .as_ref()
                    .filter(|w| w.id == *window)
                    .and_then(|w| w.inventory_slot(*slot))
                {
                    self.inventory.put(inv, *item);
                }
            }
            S2c::SetPlayerInventory { slot, item } => {
                if let Some(menu) = Inventory::menu_slot(*slot) {
                    self.inventory.put(menu, *item);
                }
            }
            S2c::PlayerPosition {
                x,
                y,
                z,
                yaw,
                pitch,
                flags,
                ..
            } => {
                // Relative flags (1.21.2+): bit 0 x, 1 y, 2 z, 3 yaw, 4 pitch.
                let rel = |bit: u32| flags & (1 << bit) != 0;
                let [px, py, pz] = self.player.pos.unwrap_or([0.0; 3]);
                let pos = [
                    if rel(0) { px + x } else { *x },
                    if rel(1) { py + y } else { *y },
                    if rel(2) { pz + z } else { *z },
                ];
                // Non-finite is a boundary error; a built packet that slips one in changes nothing.
                if pos.iter().all(|v| v.is_finite()) {
                    self.player.pos = Some(pos);
                    // The server placed the body: vanilla zeroes its velocity on a teleport.
                    let mut body = self.body.unwrap_or_default();
                    body.pos = pos;
                    body.vel = [0.0; 3];
                    self.body = Some(body);
                    self.sent_pos = Some(pos);
                }
                self.player.yaw = if rel(3) { self.player.yaw + yaw } else { *yaw };
                self.player.pitch = if rel(4) {
                    self.player.pitch + pitch
                } else {
                    *pitch
                };
            }
            S2c::BlockChangedAck { sequence } => {
                self.sequence_acked = self.sequence_acked.max(*sequence);
            }
            S2c::SetHeldSlot { slot } => {
                self.held = u8::try_from(*slot).unwrap_or(0).min(8);
            }
            S2c::TakeItemEntity {
                item,
                collector,
                amount,
            } => {
                // >>> barter (82)
                let now = self.session.server_ticks;
                self.item_takes
                    .retain(|(t, _, _)| t + HITS_KEPT_TICKS >= now);
                self.item_takes.push((now, *item, *collector));
                // <<< barter
                if Some(*collector) == self.player.entity_id {
                    let tick = self.session.server_ticks;
                    self.pickups.retain(|p| p.at_tick + HITS_KEPT_TICKS >= tick);
                    self.pickups.push(Pickup {
                        at_tick: tick,
                        item_entity: *item,
                        amount: *amount,
                    });
                }
            }
            S2c::ContainerClose { window } => {
                if self.window.as_ref().is_some_and(|w| w.id == *window) {
                    self.window = None;
                    self.click = None;
                }
            }
            S2c::SetEntityMotion { id, velocity } => {
                // Knockback on the bot: the server sets its velocity (the client's
                // `handleSetEntityMotion` sets `deltaMovement`).
                if Some(*id) == self.player.entity_id
                    && let Some(b) = self.body.as_mut()
                    && velocity.iter().all(|v| v.is_finite())
                {
                    b.vel = *velocity;
                } else if let Some(e) = self.entities.get_mut(id)
                    && velocity.iter().all(|v| v.is_finite())
                {
                    // Any other entity's velocity is kept: a fireball's heading (issue 16e).
                    e.velocity = Some(*velocity);
                }
            }
            S2c::EntityEvent { id, status } => {
                let tick = self.session.server_ticks;
                if let Some(e) = self.entities.get_mut(id) {
                    e.statuses.push((tick, *status));
                    let over = e.statuses.len().saturating_sub(ENTITY_STATUSES_KEPT);
                    e.statuses.drain(..over);
                    // >>> food (78)
                    if *status == EVENT_LOVE && is_animal(e.kind) {
                        e.in_love_until = Some(tick + LOVE_TICKS);
                    }
                    // <<< food (78)
                }
                if Some(*id) == self.player.entity_id {
                    if *status == 9 {
                        self.player.uses_finished += 1;
                    }
                } else if *status == 3
                    && let Some(e) = self.entities.get_mut(id)
                {
                    if !e.dead && e.struck {
                        self.kills += 1;
                    }
                    e.dead = true;
                    // >>> E1 (issue 20b)
                    if e.kind == EntityKind::EnderDragon && self.dragon_dead.is_none() {
                        self.dragon_dead = Some(self.session.server_ticks);
                    }
                    // <<< E1
                }
            }
            S2c::OpenScreen { window, menu } => {
                self.window = Some(Window {
                    id: *window,
                    menu: *menu,
                    block: self.used_on.take(),
                    ..Window::default()
                });
                self.click = None;
            }
            S2c::ContainerSetData {
                window,
                property,
                value,
            } => {
                if let Some(wd) = self.window.as_mut().filter(|wd| wd.id == *window) {
                    wd.properties.insert(*property, *value);
                }
            }
            // The cursor carries no state id: it never answers a click on its own (the slot the
            // click emptied or filled does).
            S2c::SetCursorItem { item } => self.inventory.set_carried(Some(*item)),
            S2c::PlayerCombatKill { player_id, death } => {
                if Some(*player_id) == self.player.entity_id {
                    self.death = Some(death.clone());
                    // >>> recovery (issue 81)
                    let open_sky = stage::open_sky(self);
                    let day_time = self.day_time();
                    self.died_at = self.body.as_ref().map(|b| {
                        let mut held: BTreeMap<ItemKind, i32> = BTreeMap::new();
                        for (k, n) in self.inventory.slots.values() {
                            *held.entry(*k).or_insert(0) += n;
                        }
                        DiedAt {
                            pos: b.pos,
                            dimension: self
                                .dimension
                                .as_ref()
                                .map(|d| d.name.clone())
                                .unwrap_or_default(),
                            tick: self.ticks,
                            server_tick: self.session.server_ticks,
                            held: held.into_iter().collect(),
                            key: death.key.clone(),
                            by: death.by.clone(),
                            open_sky,
                            day_time,
                        }
                    });
                    // <<< recovery (issue 81)
                }
            }
            S2c::DamageEvent {
                entity_id,
                source_type,
                cause,
                direct,
            } => {
                if Some(*entity_id) == self.player.entity_id {
                    let tick = self.session.server_ticks;
                    let kind =
                        |id: &Option<i32>| id.and_then(|i| self.entities.get(&i)).map(|e| e.kind);
                    let damage_type = usize::try_from(*source_type)
                        .ok()
                        .and_then(|i| data::generated::registries::DAMAGE_TYPE.get(i))
                        .map_or_else(|| format!("unknown:{source_type}"), |n| (*n).to_owned());
                    let hit = Hit {
                        at_tick: tick,
                        damage_type,
                        cause: kind(cause),
                        direct: kind(direct),
                    };
                    self.hits.retain(|h| h.at_tick + HITS_KEPT_TICKS >= tick);
                    self.hits.push(hit);
                } else {
                    // Damage on another entity was dropped before issue 16e: it is how a swing
                    // is known to land, and what wears a blaze down.
                    let tick = self.session.server_ticks;
                    let by_bot = self.player.entity_id.is_some()
                        && (*cause == self.player.entity_id || *direct == self.player.entity_id);
                    let damage_type = usize::try_from(*source_type)
                        .ok()
                        .and_then(|i| data::generated::registries::DAMAGE_TYPE.get(i))
                        .map_or_else(|| format!("unknown:{source_type}"), |n| (*n).to_owned());
                    if let Some(e) = self.entities.get_mut(entity_id) {
                        e.hurts.push(Hurt {
                            at_tick: tick,
                            damage_type,
                            by_bot,
                            cause: (*cause).or(*direct), // pumpkin (issue 80)
                        });
                        let over = e.hurts.len().saturating_sub(ENTITY_HURTS_KEPT);
                        e.hurts.drain(..over);
                    }
                }
            }
            S2c::Sound {
                sound, pos, volume, ..
            } => {
                let tick = self.session.server_ticks;
                self.hear(Heard {
                    at_tick: tick,
                    name: sound.name(),
                    pos: Some(*pos),
                    entity: None,
                    volume: *volume,
                });
            }
            S2c::SoundEntity {
                sound,
                entity,
                volume,
                ..
            } => {
                let tick = self.session.server_ticks;
                let pos = self.entities.get(entity).map(|e| e.pos);
                self.hear(Heard {
                    at_tick: tick,
                    name: sound.name(),
                    pos,
                    entity: Some(*entity),
                    volume: *volume,
                });
            }
            S2c::LevelEvent {
                event, pos, data, ..
            } => {
                let tick = self.session.server_ticks;
                self.level_events_seen += 1;
                self.level_events.push(LevelEventSeen {
                    at_tick: tick,
                    id: *event,
                    name: data::generated::events::level_event_name(*event).map(str::to_owned),
                    pos: *pos,
                    data: *data,
                });
                let over = self.level_events.len().saturating_sub(SOUNDS_KEPT);
                self.level_events.drain(..over);
            }
            // A sound stopped: nothing the bot keeps is playing (sounds are instants here).
            S2c::StopSound { .. } => {}
            S2c::RotateHead { id, yaw } => {
                if let Some(e) = self.entities.get_mut(id) {
                    e.head_yaw = Some(*yaw);
                }
            }
            S2c::SetEquipment { id, items } => {
                if let Some(e) = self.entities.get_mut(id) {
                    for (slot, item) in items {
                        match item.stack() {
                            Some((i, n)) if n > 0 => {
                                e.equipment.insert(*slot, ItemKind::from_id(i));
                            }
                            Some(_) | None => {
                                e.equipment.remove(slot);
                            }
                        }
                    }
                }
            }
            S2c::Animate { id, action } => {
                let tick = self.session.server_ticks;
                if *action == 0
                    && let Some(e) = self.entities.get_mut(id)
                {
                    e.swung_at = Some(tick);
                }
            }
            S2c::HurtAnimation { id, yaw } => {
                if Some(*id) == self.player.entity_id {
                    self.hurt_from = Some((self.session.server_ticks, *yaw));
                }
            }
            S2c::ProjectilePower { id, power } => {
                if let Some(e) = self.entities.get_mut(id) {
                    e.power = Some(*power);
                }
            }
            S2c::SetPassengers {
                vehicle,
                passengers,
            } => {
                if let Some(e) = self.entities.get_mut(vehicle) {
                    e.passengers.clone_from(passengers);
                }
                self.seat(*vehicle, passengers); // boats (73)
                self.ride_along(*vehicle); // #175
            }
            // boats (73): the server's pose for the boat it corrected; the next tick's
            // `move_vehicle` answers it.
            S2c::MoveVehicle { x, y, z, yaw, .. } => {
                if let Some(r) = self.riding.as_mut() {
                    r.boat.pos = [*x, *y, *z];
                    r.boat.yaw = *yaw;
                    self.boat_corrections += 1;
                }
            }
            S2c::Explode { center, knockback } => {
                self.explosions.push(Blast {
                    at_tick: self.session.server_ticks,
                    center: *center,
                    knockback: *knockback,
                });
                let over = self.explosions.len().saturating_sub(SOUNDS_KEPT);
                self.explosions.drain(..over);
                self.crystal_blast(*center);
            }
            S2c::BlockEntityData { pos, spawns, .. } => {
                if let Some(m) = spawns {
                    self.spawner_mobs.insert(*pos, m.clone());
                }
            }
            S2c::UpdateMobEffect {
                id,
                effect,
                amplifier,
                duration,
            } => {
                let name =
                    registry_name(data::generated::registries::MOB_EFFECT.as_slice(), *effect);
                if Some(*id) == self.player.entity_id {
                    // A duration of -1 is infinite.
                    let until = u64::try_from(*duration)
                        .map_or(u64::MAX, |d| self.session.server_ticks.saturating_add(d));
                    self.player.effects.insert(name, (*amplifier, until));
                } else if let Some(e) = self.entities.get_mut(id) {
                    e.effects.insert(name, *amplifier);
                }
            }
            S2c::RemoveMobEffect { id, effect } => {
                let name =
                    registry_name(data::generated::registries::MOB_EFFECT.as_slice(), *effect);
                if Some(*id) == self.player.entity_id {
                    self.player.effects.remove(&name);
                } else if let Some(e) = self.entities.get_mut(id) {
                    e.effects.remove(&name);
                }
            }
            S2c::UpdateAttributes { id, attributes } => {
                // The value the game computes from every modifier, multipliers too: sprinting's
                // is a multiply_total on movement_speed (physics keeps its own constants; this is
                // the server's word).
                let values = attributes.iter().map(|a| {
                    (
                        registry_name(data::generated::registries::ATTRIBUTE.as_slice(), a.id),
                        a.value(),
                    )
                });
                if Some(*id) == self.player.entity_id {
                    self.player.attributes.extend(values);
                } else if let Some(e) = self.entities.get_mut(id) {
                    e.attributes.extend(values);
                }
            }
            S2c::PlayerCombatEnter => self.player.in_combat = true,
            S2c::PlayerCombatEnd { .. } => self.player.in_combat = false,
            S2c::SetExperience { level, total, .. } => {
                self.player.experience = Some((*level, *total));
            }
            S2c::Cooldown { group, ticks } => {
                let group = group.trim_start_matches("minecraft:").to_owned();
                if *ticks > 0 {
                    let until = self.session.server_ticks + u64::try_from(*ticks).unwrap_or(0);
                    self.cooldowns.insert(group, until);
                } else {
                    self.cooldowns.remove(&group);
                }
            }
            S2c::GameEvent { event, param } => {
                let name = data::generated::events::game_event_name(i32::from(*event));
                if name == Some("win_game") {
                    self.won = true;
                }
                self.game_events.push((
                    self.session.server_ticks,
                    *event,
                    name.map(str::to_owned),
                    *param,
                ));
                let over = self.game_events.len().saturating_sub(SOUNDS_KEPT);
                self.game_events.drain(..over);
            }
            S2c::SystemChat { text, overlay } => {
                let via = if *overlay { "action_bar" } else { "system" };
                // >>> beds (79)
                if text.starts_with("block.minecraft.set_spawn") {
                    self.player.respawn_set = Some((self.session.server_ticks, self.used_on));
                }
                // <<< beds (79)
                self.say(via, text);
            }
            S2c::ActionBar { text } => self.say("action_bar", text),
            S2c::Title { text } => self.say("title", text),
            S2c::Subtitle { text } => self.say("subtitle", text),
            S2c::BossEvent { uuid, op } => match op {
                protocol::BossOp::Add { name, progress } => {
                    self.bosses.insert(*uuid, (name.clone(), *progress));
                }
                protocol::BossOp::Remove => {
                    // >>> E1 (issue 20b): the dragon's bar goes when it is killed.
                    let in_end = self
                        .dimension
                        .as_ref()
                        .is_some_and(|d| d.name == "minecraft:the_end");
                    if in_end
                        && self.dragon_dead.is_none()
                        && self.bosses.get(uuid).is_some_and(|b| {
                            b.0.to_lowercase()
                                .replace(' ', "_")
                                .contains("ender_dragon")
                        })
                    {
                        self.dragon_dead = Some(self.session.server_ticks);
                    }
                    // <<< E1
                    self.bosses.remove(uuid);
                }
                protocol::BossOp::Progress(p) => {
                    if let Some(b) = self.bosses.get_mut(uuid) {
                        b.1 = *p;
                    }
                }
                protocol::BossOp::Name(n) => {
                    if let Some(b) = self.bosses.get_mut(uuid) {
                        b.0.clone_from(n);
                    }
                }
                protocol::BossOp::Style => {}
            },
            S2c::ChunksBiomes { chunks } => self.biome_updates += chunks.len() as u64,
            S2c::SetChunkCacheCenter { x, z } => self.chunk_center = Some((*x, *z)),
            S2c::SetChunkCacheRadius { radius } => self.view_radius = Some(*radius),
            S2c::SetSimulationDistance { distance } => self.simulation_distance = Some(*distance),
            S2c::BlockDestruction {
                breaker,
                pos,
                stage,
            } => {
                if (0..=9).contains(stage) {
                    self.cracks
                        .insert(*pos, (*breaker, *stage, self.session.server_ticks));
                } else {
                    self.cracks.remove(pos);
                }
            }
            S2c::SetTime { game_time, clocks } => {
                self.game_time = Some(*game_time);
                if let Some(c) = clocks.iter().find(|c| c.clock == protocol::OVERWORLD_CLOCK) {
                    self.day_clock = Some(DayClock {
                        total_ticks: c.total_ticks,
                        game_time: *game_time,
                        rate: c.rate,
                    });
                }
            }
            S2c::SetHealth {
                health,
                food,
                saturation,
            } => {
                self.player.health = Some(*health);
                self.player.food = Some(*food);
                self.player.saturation = Some(*saturation);
            }
            S2c::RegistryData { registry, entries } => {
                if registry == biome::BIOME_REGISTRY {
                    self.biome_registry.clone_from(entries);
                }
            }
            S2c::LoginCompression { .. }
            | S2c::LoginFinished { .. }
            | S2c::LoginDisconnect { .. }
            | S2c::SelectKnownPacks
            | S2c::ConfigKeepAlive { .. }
            | S2c::ConfigPing { .. }
            | S2c::FinishConfiguration
            | S2c::ConfigDisconnect { .. }
            | S2c::KeepAlive { .. }
            | S2c::Ping { .. }
            | S2c::ChunkBatchFinished { .. }
            | S2c::StartConfiguration
            | S2c::Disconnect { .. }
            | S2c::Unknown { .. } => {}
        }
    }

    /// The block state id at `pos`: a change the server sent, else the column as received;
    /// `None` where no column is loaded.
    pub fn state_at(&self, pos: BlockPos) -> Option<u32> {
        let at = pos.chunk();
        if let Some(s) = self.overlay.get(&at).and_then(|o| o.get(&pos)) {
            return Some(*s);
        }
        self.columns.get(&at)?.state_at(pos.x, pos.y, pos.z)
    }

    /// The block at `pos`; `None` where no column is loaded.
    pub fn block_at(&self, pos: BlockPos) -> Option<BlockKind> {
        data::block_of_state(self.state_at(pos)?)
    }

    /// Whether the column under the body is loaded (physics runs only then).
    pub fn columns_loaded_under_body(&self) -> bool {
        self.body.is_some_and(|b| {
            self.columns
                .contains_key(&BlockPos::containing(b.pos[0], b.pos[1], b.pos[2]).chunk())
        })
    }

    /// The block the player stands on (just below the feet).
    pub fn block_under_player(&self) -> Option<BlockKind> {
        let [x, y, z] = self.player.pos?;
        self.block_at(BlockPos::containing(x, y - 0.01, z))
    }
}

#[cfg(test)]
mod blaze_charge {
    use super::*;

    fn entity(kind: EntityKind, flag: Option<u8>) -> Entity {
        Entity {
            kind,
            pos: [0.0; 3],
            metadata: flag
                .map(|b| (16u8, MetaValue::Byte(b)))
                .into_iter()
                .collect(),
            first_seen: 0,
            last_seen: 0,
            dead: false,
            struck: false,
            uuid: None,
            velocity: None,
            statuses: Vec::new(),
            hurts: Vec::new(),
            head_yaw: None,
            yaw: None,
            equipment: BTreeMap::new(),
            swung_at: None,
            power: None,
            spawn_velocity: None,
            passengers: Vec::new(),
            effects: BTreeMap::new(),
            attributes: BTreeMap::new(),
            seen_vel: None,
            seen_vel_at: None,
            seen_from: None,
            seen_track: Vec::new(),
            // >>> food (78)
            bobber: None,
            in_love_until: None,
            // <<< food (78)
        }
    }

    /// Issue 16: a blaze's charge flag is bit 0 of its metadata index 16; nothing else charges.
    #[test]
    fn the_charge_flag_is_bit_0_of_index_16_on_a_blaze() {
        assert!(entity(EntityKind::Blaze, Some(1)).blaze_charged());
        assert!(!entity(EntityKind::Blaze, Some(0)).blaze_charged());
        assert!(!entity(EntityKind::Blaze, None).blaze_charged());
        assert!(!entity(EntityKind::Zombie, Some(1)).blaze_charged());
    }
}

#[cfg(test)]
mod wear_tests {
    use super::*;
    use protocol::slot::Wear;

    fn set(w: &mut World, slot: i16, s: Slot) {
        w.inventory.put(slot, s);
    }

    /// Blaze wall 7: the uses left on a worn stone pickaxe come from its damage component, and
    /// an unworn one from the item's default; an item that does not wear has none.
    #[test]
    fn uses_left_reads_the_wear_and_the_default() {
        let mut w = World::new();
        let pick = ItemKind::StonePickaxe;
        set(
            &mut w,
            36,
            Slot::Item {
                item: pick.id(),
                count: 1,
                wear: Wear {
                    damage: Some(120),
                    max_damage: None,
                },
            },
        );
        assert_eq!(w.inventory.uses_left(36), Some(11));
        set(&mut w, 37, Slot::item(pick.id(), 1));
        assert_eq!(w.inventory.uses_left(37), Some(131));
        set(&mut w, 38, Slot::item(ItemKind::Cobblestone.id(), 64));
        assert_eq!(w.inventory.uses_left(38), None);
        // The slot emptied, its wear goes with it.
        set(&mut w, 36, Slot::Empty);
        assert!(!w.inventory.wear.contains_key(&36));
        assert_eq!(w.inventory.uses_left(36), None);
    }
}

#[cfg(test)]
mod entity_tests {
    use super::*;

    /// Issue 16e: a mob keeps its uuid and velocity, and damage on it is kept with whether the
    /// bot dealt it (before, damage on anything but the bot was dropped).
    #[test]
    fn a_mob_keeps_its_uuid_velocity_and_the_damage_on_it() {
        let mut w = World::new();
        w.player.entity_id = Some(1);
        w.fold(&S2c::AddEntity {
            id: 7,
            uuid: [9; 16],
            kind: EntityKind::Blaze.id(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            velocity: [0.0; 3],
        });
        w.fold(&S2c::SetEntityMotion {
            id: 7,
            velocity: [0.1, 0.0, -0.2],
        });
        w.fold(&S2c::DamageEvent {
            entity_id: 7,
            source_type: 0,
            cause: Some(1),
            direct: Some(1),
        });
        w.fold(&S2c::EntityEvent { id: 7, status: 2 });
        let e = &w.entities[&7];
        assert_eq!(e.uuid, Some([9; 16]));
        assert_eq!(e.velocity, Some([0.1, 0.0, -0.2]));
        assert_eq!(e.hurts.len(), 1);
        assert!(e.hurts[0].by_bot);
        assert_eq!(e.statuses, vec![(0, 2)]);
    }

    /// An entity-data read that stopped early is counted by serializer, and the value it would
    /// have replaced is kept.
    #[test]
    fn a_cut_short_entity_data_read_is_counted_and_keeps_the_old_value() {
        let mut w = World::new();
        w.fold(&S2c::AddEntity {
            id: 7,
            uuid: [0; 16],
            kind: EntityKind::Blaze.id(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            velocity: [0.0; 3],
        });
        w.fold(&S2c::SetEntityData {
            id: 7,
            entries: vec![(9, MetaValue::Float(20.0))],
        });
        w.fold(&S2c::SetEntityData {
            id: 7,
            entries: vec![(9, MetaValue::Unread("PARTICLE".to_owned()))],
        });
        assert_eq!(w.entities[&7].health(), Some(20.0));
        assert_eq!(w.metadata_unread.get("PARTICLE"), Some(&1));
    }
}

#[cfg(test)]
mod hearing_tests {
    use super::*;
    use protocol::SoundRef;

    /// Issue 16e: a blaze's shot is heard as a level event named from the game's table, and a
    /// sound on an entity is placed where the entity stands.
    #[test]
    fn the_world_keeps_what_it_hears_by_name() {
        let mut w = World::new();
        w.fold(&S2c::LevelEvent {
            event: 1018,
            pos: (1, 70, 2),
            data: 0,
            global: false,
        });
        assert_eq!(
            w.level_events.last().and_then(|e| e.name.as_deref()),
            Some("sound_blaze_fireball")
        );
        w.fold(&S2c::AddEntity {
            id: 5,
            uuid: [0; 16],
            kind: EntityKind::Enderman.id(),
            x: 3.0,
            y: 64.0,
            z: 4.0,
            velocity: [0.0; 3],
        });
        w.fold(&S2c::SoundEntity {
            sound: SoundRef::Inline("entity.enderman.stare".to_owned()),
            source: 5,
            entity: 5,
            volume: 2.5,
            pitch: 1.0,
        });
        let h = w.sounds.last().unwrap();
        assert_eq!(h.name, "entity.enderman.stare");
        assert_eq!(h.pos, Some([3.0, 64.0, 4.0]));
        for i in 0..(SOUNDS_KEPT + 5) {
            w.fold(&S2c::Sound {
                sound: SoundRef::Registry(u32::try_from(i).unwrap_or(0)),
                source: 0,
                pos: [0.0; 3],
                volume: 1.0,
                pitch: 1.0,
            });
        }
        assert_eq!(w.sounds.len(), SOUNDS_KEPT);
    }
}

#[cfg(test)]
mod sight_tests {
    use super::*;

    fn add(w: &mut World, id: i32, kind: EntityKind, pos: [f64; 3]) {
        w.fold(&S2c::AddEntity {
            id,
            uuid: [0; 16],
            kind: kind.id(),
            x: pos[0],
            y: pos[1],
            z: pos[2],
            velocity: [0.0; 3],
        });
    }

    /// Issue 16e: a spawner's mob comes from its block-entity data (blaze wall 4), a mob's gear
    /// and gaze are kept, and `faces` reads the game's yaw (0 toward +z, 90 toward -x).
    #[test]
    fn spawner_mob_gear_and_gaze_are_kept() {
        let mut w = World::new();
        w.fold(&S2c::BlockEntityData {
            pos: (10, 60, 10),
            kind: 9,
            spawns: Some("blaze".to_owned()),
        });
        assert_eq!(
            w.spawner_mobs.get(&(10, 60, 10)).map(String::as_str),
            Some("blaze")
        );
        add(&mut w, 4, EntityKind::WitherSkeleton, [0.0, 64.0, 0.0]);
        w.fold(&S2c::SetEquipment {
            id: 4,
            items: vec![(0, protocol::slot::Slot::item(ItemKind::StoneSword.id(), 1))],
        });
        assert_eq!(
            w.entities[&4].equipment.get(&0),
            Some(&ItemKind::StoneSword)
        );
        w.fold(&S2c::RotateHead { id: 4, yaw: 90.0 });
        let e = &w.entities[&4];
        assert_eq!(e.faces([-5.0, 64.0, 0.0], 12.0), Some(true));
        assert_eq!(e.faces([0.0, 64.0, 5.0], 12.0), Some(false));
        w.fold(&S2c::RotateHead { id: 4, yaw: 0.0 });
        assert_eq!(w.entities[&4].faces([0.0, 64.0, 5.0], 12.0), Some(true));
    }
}

#[cfg(test)]
mod body_tests {
    use super::*;
    use protocol::BossOp;

    /// Issue 56: a sprint is reported once on each change, START then STOP, with the player's
    /// entity id; before the play login gives one, nothing is sent or marked sent.
    #[test]
    fn a_sprint_is_reported_once_per_change() {
        let command = |entity, action| {
            vec![Effect::Send(C2s::PlayerCommand {
                entity,
                action,
                data: 0,
            })]
        };
        let mut w = World::new();
        assert!(w.report_sprint(true).is_empty(), "no entity id yet");
        assert!(!w.sent_sprinting);
        w.player.entity_id = Some(9);
        assert_eq!(
            w.report_sprint(true),
            command(9, PlayerCommandAction::StartSprinting)
        );
        assert!(w.report_sprint(true).is_empty(), "sent once");
        assert_eq!(
            w.report_sprint(false),
            command(9, PlayerCommandAction::StopSprinting)
        );
        assert!(w.report_sprint(false).is_empty());
    }

    /// Issue 56, through the tick: on stone, forward and sprint held, the first tick sends
    /// START_SPRINTING before its move, the next sends none, food 6 (`set_health`) stops it with
    /// STOP_SPRINTING (the world steps with the food it holds, `step_fed`), and a tick with the
    /// sprint still refused sends nothing more. As vanilla, the action is `player_command`'s,
    /// with the player's entity id and data 0.
    #[test]
    fn a_tick_reports_the_sprint_on_each_change_and_hunger_stops_it() {
        use protocol::chunk::{Paletted, Section};
        let stone = BlockKind::Stone.info().map(|i| i.first_state).unwrap();
        // An overworld column: stone up to y 63 (sections 0 to 7, y -64 to 63), air above.
        let sections = (0..24)
            .map(|i| Section {
                block_count: if i < 8 { 4096 } else { 0 },
                fluid_count: 0,
                blocks: Paletted::Single(if i < 8 { stone } else { 0 }),
                biomes: Paletted::Single(0),
            })
            .collect();
        let mut w = World::new();
        w.step(&Event::Packet(S2c::Login {
            entity_id: 9,
            view_distance: 8,
            simulation_distance: 3,
            dimension_type: 0,
            dimension: "minecraft:overworld".to_owned(),
            game_type: 0,
        }));
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: 0,
            z: 0,
            column: Arc::new(Column {
                min_y: -64,
                sections,
            }),
        }));
        w.body = Some(Body {
            pos: [8.5, 64.0, 8.5],
            on_ground: true,
            ..Body::default()
        });
        w.step(&Event::Controls(Controls {
            forward: true,
            sprint: true,
            ..Controls::default()
        }));
        let tick = |w: &mut World, n: u64| {
            w.step(&Event::Tick {
                now_ms: n * 50,
                seed: n,
            })
        };
        let commands = |out: &[Effect]| -> Vec<PlayerCommandAction> {
            out.iter()
                .filter_map(|e| match e {
                    Effect::Send(C2s::PlayerCommand {
                        entity: 9,
                        action,
                        data: 0,
                    }) => Some(*action),
                    _ => None,
                })
                .collect()
        };
        let first = tick(&mut w, 1);
        assert_eq!(
            commands(&first),
            vec![PlayerCommandAction::StartSprinting],
            "{first:?}"
        );
        let start = first
            .iter()
            .position(|e| matches!(e, Effect::Send(C2s::PlayerCommand { .. })));
        let mv = first
            .iter()
            .position(|e| matches!(e, Effect::Send(C2s::MovePlayerPosRot { .. })));
        assert!(
            start < mv && mv.is_some(),
            "START before the move: {first:?}"
        );
        assert!(w.body.is_some_and(|b| b.sprinting));
        assert!(commands(&tick(&mut w, 2)).is_empty(), "unchanged: nothing");
        w.step(&Event::Packet(S2c::SetHealth {
            health: 20.0,
            food: 6,
            saturation: 0.0,
        }));
        assert_eq!(
            commands(&tick(&mut w, 3)),
            vec![PlayerCommandAction::StopSprinting]
        );
        assert!(w.body.is_some_and(|b| !b.sprinting));
        assert!(
            commands(&tick(&mut w, 4)).is_empty(),
            "still refused: nothing"
        );
    }

    /// Issue 16e: effects, attributes, chat, the boss bar and the win reach the world by name.
    #[test]
    fn effects_chat_bosses_and_the_win_are_kept() {
        let mut w = World::new();
        w.player.entity_id = Some(1);
        let wither = data::generated::registries::MOB_EFFECT
            .iter()
            .position(|n| *n == "wither")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap();
        w.fold(&S2c::UpdateMobEffect {
            id: 1,
            effect: wither,
            amplifier: 0,
            duration: 200,
        });
        assert_eq!(w.player.effects.get("wither").map(|e| e.0), Some(0));
        let armor = data::generated::registries::ATTRIBUTE
            .iter()
            .position(|n| *n == "armor")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap();
        w.fold(&S2c::UpdateAttributes {
            id: 1,
            attributes: vec![protocol::Attribute::added(armor, 0.0, 15.0)],
        });
        assert_eq!(w.player.attributes.get("armor"), Some(&15.0));
        // The sprint modifier, a multiply_total of 0.3, is in the value.
        let speed = data::generated::registries::ATTRIBUTE
            .iter()
            .position(|n| *n == "movement_speed")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap();
        w.fold(&S2c::UpdateAttributes {
            id: 1,
            attributes: vec![protocol::Attribute {
                multiply_total: 1.3,
                ..protocol::Attribute::added(speed, 0.1, 0.0)
            }],
        });
        let v = w.player.attributes.get("movement_speed").copied().unwrap();
        assert!((v - 0.13).abs() < 1e-12, "{v}");
        w.fold(&S2c::SystemChat {
            text: "rs-l01-b00 was slain by Blaze".to_owned(),
            overlay: false,
        });
        assert_eq!(w.chat.last().map(|c| c.via.as_str()), Some("system"));
        w.fold(&S2c::BossEvent {
            uuid: [3; 16],
            op: BossOp::Add {
                name: "Ender Dragon".to_owned(),
                progress: 1.0,
            },
        });
        w.fold(&S2c::BossEvent {
            uuid: [3; 16],
            op: BossOp::Progress(0.5),
        });
        assert_eq!(w.bosses.get(&[3; 16]).map(|b| b.1), Some(0.5));
        w.fold(&S2c::GameEvent {
            event: 4,
            param: 1.0,
        });
        assert!(w.won);
        w.fold(&S2c::SetSimulationDistance { distance: 3 });
        assert_eq!(w.simulation_distance, Some(3));
    }
}

// >>> barter (82)
#[cfg(test)]
mod barter_tests {
    use super::*;

    fn piglin(w: &mut World, id: i32, kind: EntityKind) {
        w.fold(&S2c::AddEntity {
            id,
            uuid: [0; 16],
            kind: kind.id(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            velocity: [0.0; 3],
        });
    }

    /// Issue 82: a piglin's baby flag (17), its anger's sign (the Mob flags' bit 4 at 15) and
    /// its admiring (an off-hand item) read from what the server sends; a brute is never a baby
    /// nor admiring, and nothing else is aggressive by these indices.
    #[test]
    fn a_piglins_baby_anger_and_admiring_are_read() {
        let mut w = World::new();
        piglin(&mut w, 7, EntityKind::Piglin);
        let e = &w.entities[&7];
        assert!(!e.baby() && !e.aggressive() && !e.admiring());
        w.fold(&S2c::SetEntityData {
            id: 7,
            entries: vec![(15, MetaValue::Byte(4)), (17, MetaValue::Bool(true))],
        });
        w.fold(&S2c::SetEquipment {
            id: 7,
            items: vec![(1, protocol::slot::Slot::item(ItemKind::GoldIngot.id(), 1))],
        });
        let e = &w.entities[&7];
        assert!(e.baby() && e.aggressive() && e.admiring());
        w.fold(&S2c::SetEquipment {
            id: 7,
            items: vec![(1, protocol::slot::Slot::Empty)],
        });
        w.fold(&S2c::SetEntityData {
            id: 7,
            entries: vec![(15, MetaValue::Byte(0))],
        });
        let e = &w.entities[&7];
        assert!(!e.aggressive() && !e.admiring());
        piglin(&mut w, 8, EntityKind::PiglinBrute);
        w.fold(&S2c::SetEntityData {
            id: 8,
            entries: vec![(15, MetaValue::Byte(4)), (17, MetaValue::Bool(true))],
        });
        let b = &w.entities[&8];
        assert!(b.piglin() && b.aggressive() && !b.baby());
        piglin(&mut w, 9, EntityKind::Zombie);
        w.fold(&S2c::SetEntityData {
            id: 9,
            entries: vec![(15, MetaValue::Byte(4))],
        });
        assert!(!w.entities[&9].aggressive());
    }

    /// Issue 82: a drop of one is `player_action` 4 and a right-click is `interact` on the main
    /// hand, each counted.
    #[test]
    fn a_drop_and_an_interact_are_sent_and_counted() {
        let mut w = World::new();
        assert_eq!(
            w.step(&Event::Act(Act::DropOne)),
            vec![Effect::Send(C2s::PlayerAction {
                status: 4,
                pos: (0, 0, 0),
                face: 0,
                sequence: 0,
            })]
        );
        assert_eq!(
            w.step(&Event::Act(Act::Interact { entity: 7 })),
            vec![Effect::Send(C2s::Interact {
                entity: 7,
                hand: 0,
                location: [0.0, 0.975, 0.0],
                sneak: false,
            })]
        );
        assert_eq!((w.drops_sent, w.interacts_sent), (1, 1));
    }

    /// The server sends no slot update for a drop: the held stack is one fewer at once, and
    /// gone at its last (race 47027211959).
    #[test]
    fn a_drop_takes_one_from_the_held_stack() {
        let mut w = World::new();
        w.held = 8;
        w.inventory.slots.insert(44, (ItemKind::GoldIngot, 2));
        w.step(&Event::Act(Act::DropOne));
        assert_eq!(w.inventory.slots.get(&44), Some(&(ItemKind::GoldIngot, 1)));
        w.step(&Event::Act(Act::DropOne));
        assert_eq!(w.inventory.slots.get(&44), None);
        // An empty hand drops nothing and keeps nothing.
        w.step(&Event::Act(Act::DropOne));
        assert_eq!(w.drops_sent, 3);
    }

    /// Issue 82: a pickup by anyone (a piglin taking back its throw) is kept, the collector with
    /// it, as well as the bot's own.
    #[test]
    fn every_item_take_is_kept_with_its_collector() {
        let mut w = World::new();
        w.fold(&S2c::TakeItemEntity {
            item: 40,
            collector: 7,
            amount: 1,
        });
        assert_eq!(w.item_takes, vec![(0, 40, 7)]);
        assert!(w.pickups.is_empty());
    }
}
// <<< barter

#[cfg(test)]
mod potion_tests {
    use super::*;

    fn potion(p: u32, count: i32) -> Slot {
        Slot::Potion {
            item: ItemKind::Potion.id(),
            count,
            potion: p,
        }
    }

    fn id(name: &str) -> u32 {
        data::generated::registries::POTION
            .iter()
            .position(|n| *n == name)
            .and_then(|i| u32::try_from(i).ok())
            .unwrap_or(u32::MAX)
    }

    /// Issue 85: the potion a slot names is kept in the inventory, in an open window and on the
    /// cursor, and forgotten when the slot empties or holds a plain item.
    #[test]
    fn potions_are_kept_by_slot_window_and_cursor() {
        let mut w = World::new();
        w.fold(&S2c::ContainerSetSlot {
            window: 0,
            state_id: 1,
            slot: 36,
            item: potion(id("fire_resistance"), 1),
        });
        assert_eq!(w.inventory.potion_at(36), Some("fire_resistance"));
        w.fold(&S2c::ContainerSetSlot {
            window: 0,
            state_id: 2,
            slot: 36,
            item: Slot::item(ItemKind::GlassBottle.id(), 1),
        });
        assert_eq!(w.inventory.potion_at(36), None);
        w.fold(&S2c::OpenScreen {
            window: 3,
            menu: 11,
        });
        let mut slots = vec![Slot::Empty; 41];
        slots[0] = potion(id("water"), 1);
        slots[3] = Slot::item(ItemKind::NetherWart.id(), 1);
        slots[5] = potion(id("awkward"), 1);
        w.fold(&S2c::ContainerSetContent {
            window: 3,
            state_id: 4,
            slots,
            carried: Some(potion(id("water"), 1)),
        });
        let win = w
            .window
            .as_ref()
            .map(|x| x.potions.clone())
            .unwrap_or_default();
        assert_eq!(win.get(&0).copied(), Some(id("water")));
        assert_eq!(win.get(&3), None);
        // Window slot 5 is the inventory's first main slot (9).
        assert_eq!(w.inventory.potion_at(9), Some("awkward"));
        assert_eq!(w.inventory.carried_potion, Some(id("water")));
        w.fold(&S2c::ContainerSetSlot {
            window: 3,
            state_id: 5,
            slot: 0,
            item: potion(id("awkward"), 1),
        });
        let win = w
            .window
            .as_ref()
            .map(|x| x.potions.clone())
            .unwrap_or_default();
        assert_eq!(win.get(&0).copied(), Some(id("awkward")));
        w.fold(&S2c::SetCursorItem { item: Slot::Empty });
        assert_eq!(w.inventory.carried_potion, None);
    }

    /// Issue 84 wall 10: a chest window's own slot cut short (a ruin's enchanted golden shovel,
    /// race 47059134752) is counted with the inventory's, so coverage's row sees it; before, only
    /// the player's slots were counted and the row read 0.
    #[test]
    fn a_chest_windows_own_cut_slot_is_counted() {
        let mut w = World::new();
        let chest = data::generated::registries::MENU
            .iter()
            .position(|m| *m == "generic_9x3")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(2);
        w.fold(&S2c::OpenScreen {
            window: 1,
            menu: chest,
        });
        let mut slots = vec![Slot::Empty; 19];
        slots[3] = Slot::item(ItemKind::GoldNugget.id(), 1);
        slots[18] = Slot::Truncated {
            item: ItemKind::GoldenShovel.id(),
            count: 1,
            wear: protocol::slot::Wear::default(),
            stopped_at: protocol::slot::component_id("custom_name"),
        };
        w.fold(&S2c::ContainerSetContent {
            window: 1,
            state_id: 1,
            slots,
            carried: None,
        });
        assert_eq!(w.inventory.truncated, 1);
        assert_eq!(
            w.inventory.truncated_by.get("custom_name").copied(),
            Some(1)
        );
    }
}

/// #175: a rider's feet over its mount's: a spider's passenger attachment is 0.765 (the jar's
/// `EntityType`, 26.1.2); a cave spider and a chicken about their height; any other mount 1.
pub fn rider_height(mount: EntityKind) -> f64 {
    match mount {
        EntityKind::Spider => 0.765,
        EntityKind::CaveSpider => 0.5,
        EntityKind::Chicken => 0.7,
        _ => 1.0,
    }
}
