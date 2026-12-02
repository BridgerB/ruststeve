//! Scripted controls: a test harness until the planner (issue 09). A script starts once the
//! bot's start has settled (its kit or place applied, 20 server ticks after), so a real run
//! and a model run of the same moment press the same keys from the same position. Since issue
//! 10b a script also acts (digs, clicks), for the parity table's dig and craft rows.

use physics::Controls;
use world::{Act, DigStep, World};

/// What a craft script makes in window 0, from what its moment gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Craft {
    /// One log (given into hotbar slot 36) into the grid; shift-click the planks out.
    Planks,
    /// Two planks, one each into grid slots 1 and 3 (a column); shift-click the sticks out.
    Sticks,
    /// Four planks, one into each grid slot; shift-click the table out.
    Table,
    /// At a placed crafting table (issue 11a): the table placed on the block east of the feet,
    /// opened, three planks and two sticks laid as a wooden pickaxe, taken, the table closed.
    /// Given: the table (hotbar 0), 3 planks, 2 sticks.
    WoodenPickaxe,
    /// The same with 5 cobblestone and 3 sticks: a stone pickaxe, then a stone sword.
    StoneTools,
}

impl Craft {
    /// The clicks, in order: (slot, button, mode). Each changes the window, so each is
    /// answered (a click that changes nothing draws no reply).
    fn clicks(self) -> &'static [(i16, i8, i32)] {
        match self {
            Craft::Planks => &[(36, 0, 0), (1, 0, 0), (0, 0, 1)],
            Craft::Sticks => &[(36, 0, 0), (1, 1, 0), (3, 1, 0), (0, 0, 1)],
            Craft::Table => &[
                (36, 0, 0),
                (1, 1, 0),
                (2, 1, 0),
                (3, 1, 0),
                (4, 1, 0),
                (0, 0, 1),
            ],
            // The table's menu: the inventory at 10-45, so window 0's 37 and 38 are 38 and 39.
            Craft::WoodenPickaxe => &[
                (38, 0, 0),
                (1, 1, 0),
                (2, 1, 0),
                (3, 1, 0),
                (39, 0, 0),
                (5, 1, 0),
                (8, 1, 0),
                (0, 0, 1),
            ],
            Craft::StoneTools => &[
                (38, 0, 0),
                (1, 1, 0),
                (2, 1, 0),
                (3, 1, 0),
                (38, 0, 0),
                (39, 0, 0),
                (5, 1, 0),
                (8, 1, 0),
                (39, 0, 0),
                (0, 0, 1),
                // The sword: the last two cobblestone and the last stick, so the cursor ends
                // empty and nothing is put back (a click that changes nothing draws no reply).
                (38, 0, 0),
                (2, 1, 0),
                (5, 1, 0),
                (39, 0, 0),
                (8, 1, 0),
                (0, 0, 1),
            ],
        }
    }

    fn name(self) -> &'static str {
        match self {
            Craft::Planks => "planks",
            Craft::Sticks => "sticks",
            Craft::Table => "table",
            Craft::WoodenPickaxe => "wooden_pickaxe",
            Craft::StoneTools => "stone_tools",
        }
    }

    /// Whether it is made at a placed crafting table.
    fn at_table(self) -> bool {
        matches!(self, Craft::WoodenPickaxe | Craft::StoneTools)
    }
}

/// What a burrow script does (issue 18's parity rows e04 to e08, docs/problems/pearls-model.md).
/// The burrow runs east: the back wall west of B, the mouth M east of B, O east of M. The phase
/// is read from the world each tick, so a script needs no memory: the feet are in B when the
/// block west of them is solid (the back wall), else in M.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BurrowMode {
    /// From M, stare at the nearest enderman's eye until one is creepy (entity data 17), then
    /// walk west into B; in B, look at the nearest enderman's torso (feet + 1.2), never its eye.
    Hold,
    /// As `Hold`, and in B strike the nearest enderman on a full charge (an iron sword's 1.6
    /// attacks a second: 12.5 ticks; every 14th tick) while its box is within 3.0 of the eye:
    /// the attack, then the swing.
    Strike,
    /// Look at the nearest enderman's eye, wherever the feet are; never step.
    Eye,
    /// From M, stare until one is creepy, then stay in M looking at its torso.
    Near,
}

impl BurrowMode {
    fn name(self) -> &'static str {
        match self {
            BurrowMode::Hold => "hold",
            BurrowMode::Strike => "strike",
            BurrowMode::Eye => "eye",
            BurrowMode::Near => "near",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "hold" => Some(BurrowMode::Hold),
            "strike" => Some(BurrowMode::Strike),
            "eye" => Some(BurrowMode::Eye),
            "near" => Some(BurrowMode::Near),
            _ => None,
        }
    }
}

/// An enderman's eye and torso over its feet (`EntityType.ENDERMAN`: eye 2.55; the torso the
/// plan's feet + 1.2), its half width and height (0.3, 2.9).
const ENDER_EYE: f64 = 2.55;
const ENDER_TORSO: f64 = 1.2;
const ENDER_HALF: f64 = 0.3;
const ENDER_HEIGHT: f64 = 2.9;
/// The player's strike reach, eye to box (`Player.entityInteractionRange` 3.0).
const STRIKE_REACH: f64 = 3.0;
/// Ticks between strikes: an iron sword's attack speed 1.6 charges in 12.5 ticks; 14 is full.
const STRIKE_EVERY: u64 = 14;
/// Endermen farther than this are not the script's.
const ENDER_NEAR: f64 = 32.0;
/// `EnderMan.DATA_CREEPY`.
const CREEPY: u8 = 17;

/// The nearest live enderman within `ENDER_NEAR` of the feet: its id and feet.
fn nearest_ender(w: &World, feet: [f64; 3]) -> Option<(i32, [f64; 3])> {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - feet[i]).powi(2)).sum::<f64>();
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && e.kind == data::EntityKind::Enderman)
        .map(|(id, e)| (*id, e.pos))
        .filter(|(_, p)| d(*p) <= ENDER_NEAR * ENDER_NEAR)
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
}

/// Whether any enderman the world knows is creepy.
fn any_creepy(w: &World) -> bool {
    w.entities.values().any(|e| {
        !e.dead
            && e.kind == data::EntityKind::Enderman
            && matches!(
                e.metadata.get(&CREEPY),
                Some(protocol::metadata::MetaValue::Bool(true))
            )
    })
}

/// The yaw and pitch from `eye` to `at` (yaw 0 south, 90 west; pitch down positive).
fn look_at(eye: [f64; 3], at: [f64; 3]) -> (f64, f32) {
    let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
    let yaw = (-dx).atan2(dz).to_degrees();
    let pitch = -dy.atan2(dx.hypot(dz)).to_degrees();
    (yaw, pitch as f32)
}

/// The distance from `eye` to an enderman's box with feet at `at`.
fn eye_to_box(eye: [f64; 3], at: [f64; 3]) -> f64 {
    let lo = [at[0] - ENDER_HALF, at[1], at[2] - ENDER_HALF];
    let hi = [at[0] + ENDER_HALF, at[1] + ENDER_HEIGHT, at[2] + ENDER_HALF];
    (0..3)
        .map(|i| (eye[i] - eye[i].clamp(lo[i], hi[i])).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// The feet are in B: the block west of the feet cell is solid (the back wall).
fn in_back(w: &World, feet: [f64; 3]) -> bool {
    let pos = world::BlockPos::new(
        feet[0].floor() as i32 - 1,
        (feet[1] + 0.01).floor() as i32,
        feet[2].floor() as i32,
    );
    w.block_at(pos)
        .is_some_and(|k| k != data::BlockKind::Air && k != data::BlockKind::CaveAir)
}

/// A burrow script's controls this tick.
fn burrow_controls(mode: BurrowMode, w: &World) -> Controls {
    let Some(body) = w.body else {
        return Controls::default();
    };
    let feet = body.pos;
    let eye = [feet[0], feet[1] + physics::EYE_HEIGHT, feet[2]];
    let target = nearest_ender(w, feet);
    let look = |h: f64| {
        let (yaw, pitch) =
            target.map_or((270.0, 0.0), |(_, p)| look_at(eye, [p[0], p[1] + h, p[2]]));
        Controls {
            yaw,
            pitch: Some(pitch),
            ..Controls::default()
        }
    };
    let creepy = any_creepy(w);
    match mode {
        BurrowMode::Eye => look(ENDER_EYE),
        BurrowMode::Near if creepy => look(ENDER_TORSO),
        BurrowMode::Hold | BurrowMode::Strike if in_back(w, feet) => look(ENDER_TORSO),
        BurrowMode::Hold | BurrowMode::Strike if creepy => Controls {
            forward: true,
            yaw: 90.0,
            pitch: Some(0.0),
            ..Controls::default()
        },
        BurrowMode::Hold | BurrowMode::Strike | BurrowMode::Near => look(ENDER_EYE),
    }
}

/// A burrow script's acts this tick: only `Strike` acts, from B.
fn burrow_acts(mode: BurrowMode, tick: u64, w: &World) -> Vec<Act> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    if mode != BurrowMode::Strike
        || tick % STRIKE_EVERY != STRIKE_EVERY - 1
        || !in_back(w, body.pos)
    {
        return Vec::new();
    }
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    match nearest_ender(w, body.pos) {
        Some((id, at)) if eye_to_box(eye, at) <= STRIKE_REACH => {
            vec![Act::Attack { entity: id }, Act::Swing]
        }
        _ => Vec::new(),
    }
}

/// A thrown eye's look up (degrees, pitch negative is up): never down at a block, where a use
/// would go to the block (clojurecraft stronghold.clj's throw-pitch: a use at an end portal
/// frame fills it).
const EYE_PITCH: f32 = -20.0;
/// How far a dropped eye is fetched from (the plan's pickup radius, 19c).
const FETCH_NEAR: f64 = 24.0;
/// On the plane, this near the dropped eye the walk stops (the touch box reaches 1.3 from the
/// feet's middle: the player's half width 0.3 grown by 1).
const FETCH_STOP: f64 = 0.4;

/// The nearest dropped eye of ender within `FETCH_NEAR` of the feet: its feet.
fn nearest_eye_item(w: &World, feet: [f64; 3]) -> Option<[f64; 3]> {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - feet[i]).powi(2)).sum::<f64>();
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && e.kind == data::EntityKind::Item
                && e.item().is_some_and(|(k, _)| k == data::ItemKind::EnderEye)
        })
        .map(|e| e.pos)
        .filter(|p| d(*p) <= FETCH_NEAR * FETCH_NEAR)
        .filter(|p| !on_tree(w, *p))
        .min_by(|a, b| d(*a).total_cmp(&d(*b)))
}

/// Whether an item rests on a tree, leaves or a log: a canopy or a trunk's top the walk cannot
/// reach (issue 19, parities 45688030470, 45691653069 and 45694311575: dropped eyes on trees 5 to
/// 9 over the feet, never taken, real and model alike). Its top face is the one the item lies
/// on, so it is seen.
fn on_tree(w: &World, p: [f64; 3]) -> bool {
    let under = world::BlockPos::new(
        p[0].floor() as i32,
        (p[1] - 0.01).floor() as i32,
        p[2].floor() as i32,
    );
    let tree = |k: &data::BlockKind| {
        ["leaves", "logs"]
            .iter()
            .any(|t| data::generated::tags::block_tag(t).is_some_and(|kinds| kinds.contains(k)))
    };
    w.block_at(under).is_some_and(|k| tree(&k))
}

/// A fetch script's controls: still until a dropped eye is seen, then forward at it, holding
/// jump (a step or a slope is climbed), until it is under the feet; once thrown, with no eye in
/// flight and none on the ground (one on a tree is given up), back to `home`'s middle.
fn fetch_controls(w: &World, thrown: bool, home: Option<[i32; 3]>) -> Controls {
    let Some(body) = w.body else {
        return Controls::default();
    };
    let flying = w
        .entities
        .values()
        .any(|e| e.kind == data::EntityKind::EyeOfEnder);
    let to = match (nearest_eye_item(w, body.pos), home) {
        (Some(at), _) => at,
        (None, Some(h)) if thrown && !flying => [
            f64::from(h[0]) + 0.5,
            f64::from(h[1]),
            f64::from(h[2]) + 0.5,
        ],
        (None, _) => {
            return Controls {
                pitch: Some(EYE_PITCH),
                ..Controls::default()
            };
        }
    };
    let (dx, dz) = (to[0] - body.pos[0], to[2] - body.pos[2]);
    if dx.hypot(dz) <= FETCH_STOP {
        return Controls::default();
    }
    Controls {
        forward: true,
        jump: true,
        yaw: (-dx).atan2(dz).to_degrees(),
        pitch: Some(0.0),
        ..Controls::default()
    }
}

/// An end crystal's box over its position (`EntityType.END_CRYSTAL`: 2.0 wide, 2.0 tall).
const CRYSTAL_HALF: f64 = 1.0;
const CRYSTAL_HEIGHT: f64 = 2.0;
/// Crystals and dragons farther than this are not a script's.
const END_NEAR: f64 = 32.0;

/// The nearest live entity of `kind` within `END_NEAR` of the feet: its id and position.
fn nearest_of(w: &World, kind: data::EntityKind, feet: [f64; 3]) -> Option<(i32, [f64; 3])> {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - feet[i]).powi(2)).sum::<f64>();
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && e.kind == kind)
        .map(|(id, e)| (*id, e.pos))
        .filter(|(_, p)| d(*p) <= END_NEAR * END_NEAR)
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
}

/// The distance from `eye` to a box of half width `half` and height `h` with its feet at `at`.
fn eye_to(eye: [f64; 3], at: [f64; 3], half: f64, h: f64) -> f64 {
    let lo = [at[0] - half, at[1], at[2] - half];
    let hi = [at[0] + half, at[1] + h, at[2] + half];
    (0..3)
        .map(|i| (eye[i] - eye[i].clamp(lo[i], hi[i])).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// The top of the first block under the feet with a collision box, within 64: what a fall
/// lands on (a fluid has none).
pub fn ground_under(w: &World, feet: [f64; 3]) -> Option<f64> {
    let (x, z) = (feet[0].floor() as i32, feet[2].floor() as i32);
    let top = (feet[1] - 0.01).floor() as i32;
    (0..64).map(|d| top - d).find_map(|y| {
        let k = w.block_at(world::BlockPos::new(x, y, z))?;
        let solid = !matches!(
            k,
            data::BlockKind::Air
                | data::BlockKind::CaveAir
                | data::BlockKind::VoidAir
                | data::BlockKind::Water
                | data::BlockKind::Lava
        );
        solid.then_some(f64::from(y + 1))
    })
}

/// What a scripted bot presses.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Script {
    /// Issue 06's staircase: 40 ticks south then 40 west, over and over, jumping for the first
    /// 6 ticks of each west leg.
    WalkSquare,
    /// Forward along one yaw, never jumping.
    Straight { yaw: f64 },
    /// Forward along one yaw, holding jump: ledges and steps are climbed, water swum.
    JumpForward { yaw: f64 },
    /// Nothing pressed.
    Still,
    /// Forward along one yaw, sneaking: the walk stops at an edge (`sneak:<yaw>`).
    SneakForward { yaw: f64 },
    /// Standing still, sneaking: the server holds the shift key (`crouch`; magma does not burn).
    Crouch,
    /// Standing still, dig the block under the feet: START at tick 0, FINISH at `finish`.
    DigDown { finish: u64 },
    /// Standing still, craft in window 0: one click per round trip (the next only once the
    /// last moved the window's state id).
    Craft(Craft),
    /// Standing still facing `yaw`, attack the nearest living entity within 5 blocks every
    /// `every` ticks (issue 12a): `attack:<every>:<yaw>`.
    Attack { every: u64, yaw: f64 },
    /// Standing still, start using the held item at tick `at` (eating): `eat:<tick>`.
    Eat { at: u64 },
    /// Standing still, smelt in a furnace (issue 13a): `smelt:<take>`. The given furnace (hotbar
    /// 0) placed east of the feet and opened; the fuel (hotbar 2) then the input (hotbar 1) put
    /// in whole; at script tick `take` the result shift-clicked out, then the window closed.
    Smelt { take: u64 },
    /// Standing still, a chest's shift-clicks (issue 77, brain/ruststeve/design/chests.md):
    /// `chest:<in>:<out>`. The given chest (hotbar 0) placed east of the feet and opened; `in`
    /// shift-clicks of the first inventory slot holding anything but the chest's own kind, then
    /// `out` of the first chest slot holding anything; then the window closed. The server's
    /// `ChestMenu.quickMoveStack` order is what the parity row compares.
    Chest { stash: u8, fetch: u8 },
    /// Standing still looking along `yaw` and `pitch` from the start, use the held item at tick
    /// `at` (issue 14a: a bucket): `use:<tick>:<yaw>:<pitch>`.
    Use { at: u64, yaw: f64, pitch: f32 },
    /// Standing still, use the held item on a face of the block `dx dy dz` from the feet cell at
    /// tick `at` (issue 14a: flint and steel on a frame): `light:<tick>:<dx>:<dy>:<dz>:<face>`.
    Light {
        at: u64,
        dx: i32,
        dy: i32,
        dz: i32,
        face: i8,
    },
    /// Issue 18's burrow rows (`burrow:<mode>`): the look and the step read from the world each
    /// tick (`steer`).
    Burrow(BurrowMode),
    /// Issue 19's y02 (`fetch:<tick>`): standing still looking up (`EYE_PITCH`), use the held
    /// item (an eye of ender) at tick `at`; then walk to the nearest dropped eye once one is
    /// seen, until it is under the feet; then, given a `home` feet cell (the parity row's start:
    /// the drop's kick is the server's roll, so where the walk stops is chance), back to it.
    Fetch { at: u64, home: Option<[i32; 3]> },
    /// Issue 19's y04 (`break:<finish>:<dx>:<dy>:<dz>`): standing still, dig the block `dx dy dz`
    /// from the feet cell, START at tick 0 on its face toward the feet, FINISH at `finish`; then
    /// look at it.
    Break {
        finish: u64,
        dx: i32,
        dy: i32,
        dz: i32,
    },
    /// Issue 20's e03 (`crystal:<every>`): standing still looking at the nearest end crystal's
    /// middle, attack it every `every` ticks while its box is within the strike's reach (3.0)
    /// of the eye.
    Crystal { every: u64 },
    /// Issue 20's e05 (`dragon:<every>:<part>`): standing still looking at the nearest dragon,
    /// attack its part `part` (the dragon's id + part: 1 the head, 2 the neck, 3 the body,
    /// `EnderDragon`'s sub-entities in order) every `every` ticks. The server judges the reach
    /// on the part's own box; the client is never told where the parts are.
    Dragon { every: u64, part: i32 },
    /// Issue 20's e06 (`clutch:<yaw>:<walk>:<above>`): looking straight down, forward along
    /// `yaw` for the first `walk` ticks (off a pillar's edge), then use the held item (a water
    /// bucket), falling, every tick from when the feet are `above` or less over the ground under
    /// them until it is poured.
    Clutch { yaw: f64, walk: u64, above: f64 },
    /// Issue 20's e09 sweep (`pour:<yaw>:<walk>:<before>`): e06's walk off a pillar looking
    /// down, then one use of the held water bucket only: on the tick whose prediction (the
    /// body's own fall, gravity and drag, from its position and velocity) lands `before` ticks
    /// on (1: the very move that lands), or with `before` 0 on the first tick the eye is within
    /// the bucket's 4.5 reach of the ground under it. No second try: the row says whether that
    /// one use placed water and what the fall cost.
    Pour { yaw: f64, walk: u64, before: u64 },
    // >>> E8 (issue 20, the bow line): e07.
    /// Issue 20's e07 (`bow:<at>`): standing still aimed by `plan::bow::aim` at the nearest end
    /// crystal within 64 (the low arc through its box's middle), use the held bow at tick `at`
    /// and let go `plan::bow::DRAW_HOLD` ticks later: does an arrow from the ground destroy it?
    Bow { at: u64 },
    // <<< E8
    // >>> barter (82)
    /// Issue 82's p01 (`barter:<at>:<hand|drop>`): standing still looking at the nearest adult
    /// piglin within `BARTER_NEAR` (its middle for a right-click, its feet for a drop), hold the
    /// gold ingot, and at tick `at` give it once: `Act::Interact` or `Act::DropOne`.
    Barter { at: u64, how: plan::give::How },
    /// Issue 82's p04 (`barter:<at>:auto`): as `Barter`, the give chosen at tick `at` as the
    /// barter plan chooses it: a right-click when the piglin's middle is within
    /// `plan::give::HAND_REACH` of the eye, else a drop.
    BarterAuto { at: u64 },
    // <<< barter
    /// Issue 76's b rows (`bowmob:<at>`): standing still aimed by `plan::bow::aim_moving` at the
    /// nearest live mob within 64, led by its seen velocity; the use at tick `at`, the release
    /// `plan::bow::DRAW_HOLD` ticks later: does the led arrow hit a still or a walking mob?
    BowMob { at: u64 },
    // >>> food (78)
    /// Issue 78's f01 (`fish:<at>:<yaw>:<pitch>`): standing still looking along `yaw` and
    /// `pitch`, use the held fishing rod at tick `at` (a cast), then use it once more when the
    /// bot's own bobber bites (a reel, `World::reeled` keeping it to one): is a catch counted?
    Fish { at: u64, yaw: f64, pitch: f32 },
    // <<< food (78)
    /// Issue 56's p02 rows (`sprint:<yaw>`, `sprint:<yaw>:<from>`, `sprintjump:<yaw>`): standing
    /// still until script tick `from`, then forward along `yaw` with the sprint key held (and
    /// jump, for a sprint-jump). The body sprints only while `physics::sprint_allowed` holds.
    SprintForward { yaw: f64, jump: bool, from: u64 },
    /// Issue 70's p03 rows (`keys:<keys>:<yaw>`): facing `yaw` from the start, the move keys
    /// held every tick, the body moving relative to the look (`physics::Controls`'s `back`,
    /// `left`, `right` beside `forward`). `<keys>` is one or more of `f` (forward), `b` (back),
    /// `l` (left), `r` (right) and `s` (the sprint key: the body sprints only while
    /// `physics::sprint_allowed` holds, so never without a forward impulse), each at most once,
    /// named in that order: `keys:b:90` backs east facing west, `keys:l:0` strafes east facing
    /// south, `keys:r:180` strafes east facing north, `keys:fl:0` walks south-east facing south.
    /// Issue 71 adds `j` (jump, named last): `keys:j:0` swims up in place, `keys:fj:90` swims
    /// west holding jump.
    Keys {
        yaw: f64,
        forward: bool,
        back: bool,
        left: bool,
        right: bool,
        sprint: bool,
        #[serde(default)]
        jump: bool,
    },
    // >>> crit (74)
    /// Issue 74's c01 rows (`crit:<mode>`): `CRIT_BLOWS` full-charge blows on the nearest mob
    /// within `CRIT_NEAR` of the feet, in the way `mode` names.
    Crit { mode: CritMode },
    // <<< crit (74)
    // >>> boats (73)
    /// Issue 73's b-rows (`boat:<board|straight|turn|leave|pick>`): facing south, the nearest
    /// boat boarded at tick `BOARD_AT` (or struck until it breaks), then paddled.
    Boat { mode: BoatMode },
    // <<< boats (73)
}

// >>> boats (73)
/// What a boat row does (docs/problems/boats.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoatMode {
    /// Board and sit.
    Board,
    /// Board, paddle forward from `PADDLE_FROM` until `PADDLE_TO`, and coast.
    Straight,
    /// As `Straight`, the right key held with it for the first `TURN_TICKS`.
    Turn,
    /// As `Straight`, then the shift key from `LEAVE_AT` for `LEAVE_TICKS`.
    Leave,
    /// No boarding: a blow every `BLOW_EVERY` ticks until the boat is broken, then forward onto
    /// its item.
    Pick,
}

/// Script ticks (issue 73): the boat falls into the water and settles before it is boarded, and
/// the rider's teleport is answered before the keys.
const BOARD_AT: u64 = 30;
const PADDLE_FROM: u64 = 50;
const PADDLE_TO: u64 = 110;
const TURN_TICKS: u64 = 12;
const LEAVE_AT: u64 = 130;
const LEAVE_TICKS: u64 = 4;
const BLOW_EVERY: u64 = 6;
/// The walk onto the broken boat's item: nine fist blows 6 ticks apart from 30 break it by 84.
const PICK_FROM: u64 = 110;
const PICK_TO: u64 = 130;

impl BoatMode {
    fn name(self) -> &'static str {
        match self {
            BoatMode::Board => "board",
            BoatMode::Straight => "straight",
            BoatMode::Turn => "turn",
            BoatMode::Leave => "leave",
            BoatMode::Pick => "pick",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "board" => Some(BoatMode::Board),
            "straight" => Some(BoatMode::Straight),
            "turn" => Some(BoatMode::Turn),
            "leave" => Some(BoatMode::Leave),
            "pick" => Some(BoatMode::Pick),
            _ => None,
        }
    }

    fn controls(self, tick: u64) -> Controls {
        let paddles = match self {
            BoatMode::Straight | BoatMode::Turn | BoatMode::Leave => {
                (PADDLE_FROM..PADDLE_TO).contains(&tick)
            }
            // Onto the drop.
            BoatMode::Pick => (PICK_FROM..PICK_TO).contains(&tick),
            BoatMode::Board => false,
        };
        Controls {
            forward: paddles,
            right: self == BoatMode::Turn
                && (PADDLE_FROM..PADDLE_FROM + TURN_TICKS).contains(&tick),
            sneak: self == BoatMode::Leave && (LEAVE_AT..LEAVE_AT + LEAVE_TICKS).contains(&tick),
            yaw: 0.0,
            pitch: Some(30.0),
            ..Controls::default()
        }
    }

    fn acts(self, tick: u64, w: &World) -> Vec<Act> {
        let due = match self {
            BoatMode::Pick => tick >= BOARD_AT && tick.is_multiple_of(BLOW_EVERY),
            BoatMode::Board | BoatMode::Straight | BoatMode::Turn | BoatMode::Leave => {
                tick == BOARD_AT
            }
        };
        let (true, Some(body)) = (due, w.body) else {
            return Vec::new();
        };
        let near = w
            .entities
            .iter()
            .filter(|(_, e)| world::is_boat(e.kind))
            .map(|(id, e)| {
                let d = (0..3)
                    .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                    .sum::<f64>();
                (d, *id)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match (near, self) {
            (Some((_, entity)), BoatMode::Pick) => vec![Act::Attack { entity }, Act::Swing],
            (Some((_, entity)), _) => vec![Act::Interact { entity }],
            (None, _) => Vec::new(),
        }
    }
}
// <<< boats (73)

// >>> barter (82)
/// A piglin farther than this is not a barter row's (p01's pen holds it 2 east).
const BARTER_NEAR: f64 = 8.0;

/// The nearest live adult piglin (never a brute) within `BARTER_NEAR` of the feet.
fn nearest_piglin(w: &World, feet: [f64; 3]) -> Option<(i32, [f64; 3])> {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - feet[i]).powi(2)).sum::<f64>();
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && e.kind == data::EntityKind::Piglin && !e.baby())
        .map(|(id, e)| (*id, e.pos))
        .filter(|(_, p)| d(*p) <= BARTER_NEAR * BARTER_NEAR)
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
}

/// The look at the barter row's piglin: its middle (0.975 up) for a right-click, its feet for a
/// drop.
fn barter_controls(w: &World, how: plan::give::How) -> Controls {
    let Some(body) = w.body else {
        return Controls::default();
    };
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    match nearest_piglin(w, body.pos) {
        Some((_, p)) => {
            let up = match how {
                plan::give::How::Hand => 0.975,
                plan::give::How::Drop => 0.0,
            };
            let (yaw, pitch) = look_at(eye, [p[0], p[1] + up, p[2]]);
            Controls {
                yaw,
                pitch: Some(pitch),
                ..Controls::default()
            }
        }
        None => Controls::default(),
    }
}

/// How the auto give goes: a right-click when the nearest piglin's middle is within
/// `plan::give::HAND_REACH` of the eye, else a drop (also with no piglin seen).
fn barter_auto_how(w: &World) -> plan::give::How {
    let reach = w.body.and_then(|b| {
        let eye = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
        nearest_piglin(w, b.pos).map(|(_, p)| {
            let mid = [p[0], p[1] + 0.975, p[2]];
            (0..3)
                .map(|i| (mid[i] - eye[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        })
    });
    match reach {
        Some(d) if d <= plan::give::HAND_REACH => plan::give::How::Hand,
        Some(_) | None => plan::give::How::Drop,
    }
}

/// Before `at`, the next step toward holding the gold ingot; at `at`, the give.
fn barter_acts(w: &World, tick: u64, at: u64, how: plan::give::How) -> Vec<Act> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    if tick < at {
        return match plan::hold::toward(w, data::ItemKind::GoldIngot) {
            plan::hold::Hold::Act(a) => vec![a],
            plan::hold::Hold::Held | plan::hold::Hold::Wait | plan::hold::Hold::Missing => {
                Vec::new()
            }
        };
    }
    match (tick == at, nearest_piglin(w, body.pos), how) {
        (true, Some((id, _)), plan::give::How::Hand) => vec![Act::Interact { entity: id }],
        (true, Some(_), plan::give::How::Drop) => vec![Act::DropOne],
        (true, None, _) | (false, _, _) => Vec::new(),
    }
}
// <<< barter
// >>> crit (74)
/// How the c01 rows strike (docs/problems/crits.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CritMode {
    /// Standing, looking at the mob: each blow when the swing is charged (`crit:plain`).
    Plain,
    /// As `plan::strike::when` says: a jump, and each blow on the arc's fall (`crit:jump`).
    Jump,
    /// Sprint-jumping round the mob, each blow charged on the fall of a jump while sprinting
    /// (`crit:sprint`): never a crit (`canCriticalAttack`: not sprinting).
    Sprint,
}

impl CritMode {
    fn name(self) -> &'static str {
        match self {
            CritMode::Plain => "plain",
            CritMode::Jump => "jump",
            CritMode::Sprint => "sprint",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "plain" => Some(CritMode::Plain),
            "jump" => Some(CritMode::Jump),
            "sprint" => Some(CritMode::Sprint),
            _ => None,
        }
    }
}

/// Blows a c01 row strikes: three of an iron sword's plain 5.9 on a zombie (armour 2) leave it
/// alive at 2.3; three crits of 8.86 kill it (probe 46205419906).
pub const CRIT_BLOWS: u64 = 3;
/// The blows are due at script ticks `CRIT_FIRST`, then every `CRIT_EVERY` (a script holds no
/// state, and the world's last attack is in server ticks a `set_time` apart): 24 is two jumps'
/// arcs, over an iron sword's 12.5-tick charge and the mob's 20 ticks of invulnerability, so each
/// blow is full and lands whole.
const CRIT_FIRST: u64 = 10;
const CRIT_EVERY: u64 = 24;
/// The row's mob is looked for within this of the feet (summoned 1 off; knocked on by each blow).
const CRIT_NEAR: f64 = 5.0;
/// The sprint row's circle round the mob: its radius, and how hard the heading turns back to it.
const CRIT_CIRCLE: f64 = 1.6;
const CRIT_CIRCLE_PULL: f64 = 1.0;

/// Ticks until the row's next blow is due.
fn crit_due(tick: u64) -> u64 {
    if tick < CRIT_FIRST {
        CRIT_FIRST - tick
    } else {
        (CRIT_EVERY - (tick - CRIT_FIRST) % CRIT_EVERY) % CRIT_EVERY
    }
}

/// The c01 row's mob: the nearest live mob (never a player: attacking one kicks) within
/// `CRIT_NEAR`, as a strike target with a zombie's box.
fn crit_target(w: &World, feet: [f64; 3]) -> Option<(i32, plan::strike::Target)> {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - feet[i]).powi(2)).sum::<f64>();
    w.entities
        .iter()
        .filter(|(_, e)| {
            !e.dead
                && e.kind != data::EntityKind::Player
                && data::generated::mobs::MOBS
                    .iter()
                    .any(|m| m.entity == e.kind)
        })
        .map(|(id, e)| (*id, e.kind, e.pos))
        .filter(|(_, _, p)| d(*p) <= CRIT_NEAR * CRIT_NEAR)
        .min_by(|a, b| d(a.2).total_cmp(&d(b.2)))
        .map(|(id, kind, pos)| (id, plan::strike::Target::of(kind, false, pos, 0.3, 1.95)))
}

/// What `plan::strike::when` says this tick for a c01 row (`None` with no body, mob or rules).
/// The sprint row asks it for a body not sprinting: it jumps and strikes when a walking body
/// would crit, so the only difference the server sees is the sprint.
fn crit_choice(w: &World, tick: u64) -> Option<(i32, plan::strike::Strike)> {
    let body = physics::Body {
        sprinting: false,
        ..w.body?
    };
    let (id, target) = crit_target(w, body.pos)?;
    let rules = plan::strike::CritRules::compiled().ok()?;
    let weapon = plan::strike::Weapon {
        item: plan::dig::held_item(w),
        due: crit_due(tick),
    };
    let guard = plan::strike::Guard {
        danger_health: 0.0,
        blow: &[],
        reach: STRIKE_REACH,
        // The row's zombie has no AI: it never swings.
        foe_next: plan::strike::FoeNext::NotMelee,
    };
    Some((
        id,
        plan::strike::when(w, &body, &target, &weapon, &guard, &rules),
    ))
}

fn crit_controls(mode: CritMode, tick: u64, w: &World) -> Controls {
    let Some(body) = w.body else {
        return Controls::default();
    };
    let Some((_, target)) = crit_target(w, body.pos) else {
        return Controls::default();
    };
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    let (yaw, pitch) = look_at(eye, [target.pos[0], target.pos[1] + 1.0, target.pos[2]]);
    let jump = crit_choice(w, tick).is_some_and(|(_, s)| s == plan::strike::Strike::Jump);
    match mode {
        CritMode::Plain => Controls {
            yaw,
            pitch: Some(pitch),
            ..Controls::default()
        },
        CritMode::Jump => Controls {
            yaw,
            pitch: Some(pitch),
            jump,
            ..Controls::default()
        },
        CritMode::Sprint => {
            // Round the mob counter-clockwise: the tangent, turned in or out by how far the
            // body is off the circle.
            let r = [body.pos[0] - target.pos[0], body.pos[2] - target.pos[2]];
            let len = r[0].hypot(r[1]).max(1e-6);
            let out = [r[0] / len, r[1] / len];
            let pull = CRIT_CIRCLE_PULL * (CRIT_CIRCLE - len);
            let dir = [-out[1] + pull * out[0], out[0] + pull * out[1]];
            // A sprint hit ends the server's sprint (`causeExtraKnockback`); the vanilla client
            // ends its own too and starts again the next tick with the key held. The tick after
            // each blow lets go of the key, so the next blow is sprinting on both sides.
            let after_blow = tick > CRIT_FIRST && crit_due(tick) == CRIT_EVERY - 1;
            Controls {
                forward: true,
                jump,
                sprint: !after_blow,
                yaw: (-dir[0]).atan2(dir[1]).to_degrees(),
                pitch: Some(pitch),
                ..Controls::default()
            }
        }
    }
}

fn crit_acts(mode: CritMode, tick: u64, w: &World) -> Vec<Act> {
    if w.attacks_sent >= CRIT_BLOWS {
        return Vec::new();
    }
    let (Some(body), Some((id, choice))) = (w.body, crit_choice(w, tick)) else {
        return Vec::new();
    };
    let in_reach = crit_target(w, body.pos).is_some_and(|(_, t)| {
        t.reach_from([body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]]) <= STRIKE_REACH
    });
    let strike = match mode {
        CritMode::Plain => crit_due(tick) == 0 && body.on_ground && in_reach,
        CritMode::Jump => matches!(choice, plan::strike::Strike::Hit(_)),
        CritMode::Sprint => {
            body.sprinting && matches!(choice, plan::strike::Strike::Hit(_)) && in_reach
        }
    };
    if strike {
        vec![Act::Attack { entity: id }, Act::Swing]
    } else {
        Vec::new()
    }
}
// <<< crit (74)

// >>> E8 (issue 20, the bow line)
/// The nearest live end crystal within 64 of the feet, and the bow's aim at it from there.
fn bow_aim(w: &World) -> Option<plan::bow::Aim> {
    let body = w.body?;
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - body.pos[i]).powi(2)).sum::<f64>();
    let (_, at) = w
        .entities
        .iter()
        .filter(|(_, e)| !e.dead && e.kind == data::EntityKind::EndCrystal)
        .map(|(id, e)| (*id, e.pos))
        .filter(|(_, p)| d(*p) <= 64.0 * 64.0)
        .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))?;
    // A row's arena is open air: only a loaded full block stops the arrow here.
    let mut blocked = |c: (i32, i32, i32)| w.solid(c.0, c.1, c.2).is_some();
    plan::bow::aim(body.pos, at, &mut blocked).ok()
}
// <<< E8

/// Issue 76: the nearest live monster within 64 (a row's target; the animals a real arena holds
/// are not: parity 46174012337's b01 took a squid 27 off in a pond for its target and never
/// aimed), and the led aim at it. Its position is carried forward by its seen velocity over the
/// sample's age and one tick more (the release goes out before the tick's look).
fn bow_mob_aim(w: &World) -> Option<plan::bow::Aim> {
    let body = w.body?;
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - body.pos[i]).powi(2)).sum::<f64>();
    let e = w
        .entities
        .values()
        .filter(|e| !e.dead && e.kind != data::EntityKind::EndCrystal)
        .filter(|e| {
            data::generated::mobs::mob(e.kind)
                .is_some_and(|m| m.category == data::generated::mobs::MobCategory::Monster)
        })
        .filter(|e| d(e.pos) <= 64.0 * 64.0)
        .min_by(|a, b| d(a.pos).total_cmp(&d(b.pos)))?;
    let target = plan::bow::body_of(e.kind)?;
    let vel = e.seen_vel_now(w.ticks).unwrap_or([0.0; 3]);
    #[allow(clippy::cast_precision_loss)]
    let age = e.seen_vel_at.map_or(0, |at| w.ticks.saturating_sub(at)) as f64 + 1.0;
    let pos = [0, 1, 2].map(|i| e.pos[i] + vel[i] * age);
    let mut blocked = |c: (i32, i32, i32)| w.solid(c.0, c.1, c.2).is_some();
    plan::bow::aim_moving(body.pos, pos, vel, target, 0.0, 64.0, &mut blocked).ok()
}

/// Reach of a use along the look (`Player.blockInteractionRange`: 4.5).
const USE_REACH: f64 = 4.5;

/// Ticks until the body's fall lands on `ground`: its moves are its velocity, then gravity and
/// drag (physics' `step` in air); 1 when the next move lands. `None` past 200 ticks or rising
/// off the ground.
pub fn ticks_to_land(pos_y: f64, vel_y: f64, ground: f64) -> Option<u64> {
    let (mut y, mut v) = (pos_y, vel_y);
    (1..=200).find(|_| {
        y += v;
        v = (v - physics::GRAVITY) * physics::VERTICAL_DRAG;
        y <= ground
    })
}

/// The face of a block `dx dy dz` from the feet cell that looks back at the feet (0 down, 1 up,
/// 2 north, 3 south, 4 west, 5 east): the axis with the largest step.
fn face_toward(dx: i32, dy: i32, dz: i32) -> i8 {
    let (ax, ay, az) = (dx.abs(), dy.abs(), dz.abs());
    match (ax >= ay && ax >= az, ay >= az) {
        (true, _) if dx > 0 => 4,
        (true, _) => 5,
        (false, true) if dy > 0 => 0,
        (false, true) => 1,
        (false, false) if dz > 0 => 2,
        (false, false) => 3,
    }
}

impl Script {
    /// The controls this tick, read from the world where a script needs it (a burrow script's
    /// look follows the enderman); every other script's are `controls(tick)`.
    pub fn steer(self, tick: u64, w: &World) -> Controls {
        match self {
            Script::Burrow(mode) => burrow_controls(mode, w),
            Script::Fetch { at, home } => fetch_controls(w, tick > at, home),
            // >>> E8
            Script::Bow { .. } => bow_aim(w).map_or_else(Controls::default, |a| Controls {
                yaw: a.yaw,
                pitch: Some(a.pitch),
                ..Controls::default()
            }),
            Script::BowMob { .. } => bow_mob_aim(w).map_or_else(Controls::default, |a| Controls {
                yaw: a.yaw,
                pitch: Some(a.pitch),
                ..Controls::default()
            }),
            // <<< E8
            Script::Barter { how, .. } => barter_controls(w, how), // barter (82)
            Script::BarterAuto { .. } => barter_controls(w, barter_auto_how(w)), // barter (82)
            Script::Crystal { .. } | Script::Dragon { .. } => {
                let kind = match self {
                    Script::Crystal { .. } => data::EntityKind::EndCrystal,
                    _ => data::EntityKind::EnderDragon,
                };
                let Some(body) = w.body else {
                    return Controls::default();
                };
                let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
                match nearest_of(w, kind, body.pos) {
                    Some((_, p)) => {
                        let (yaw, pitch) = look_at(eye, [p[0], p[1] + 1.0, p[2]]);
                        Controls {
                            yaw,
                            pitch: Some(pitch),
                            ..Controls::default()
                        }
                    }
                    None => Controls::default(),
                }
            }
            // >>> crit (74)
            Script::Crit { mode } => crit_controls(mode, tick, w),
            // <<< crit (74)
            other => other.controls(tick),
        }
    }

    pub fn controls(self, tick: u64) -> Controls {
        match self {
            Script::WalkSquare => {
                let side = (tick / 40) % 4;
                let into_side = tick % 40;
                Controls {
                    forward: true,
                    jump: side % 2 == 1 && into_side < 6,
                    sneak: false,
                    yaw: [0.0, 90.0, 0.0, 90.0][side as usize],
                    pitch: None,
                    sprint: false,
                    ..Controls::default()
                }
            }
            Script::Straight { yaw } => Controls {
                forward: true,
                jump: false,
                sneak: false,
                yaw,
                pitch: None,
                sprint: false,
                ..Controls::default()
            },
            Script::JumpForward { yaw } => Controls {
                forward: true,
                jump: true,
                sneak: false,
                yaw,
                pitch: None,
                sprint: false,
                ..Controls::default()
            },
            Script::SneakForward { yaw } => Controls {
                forward: true,
                jump: false,
                sneak: true,
                yaw,
                pitch: None,
                sprint: false,
                ..Controls::default()
            },
            Script::SprintForward { yaw, jump, from } => Controls {
                forward: tick >= from,
                jump: jump && tick >= from,
                sprint: tick >= from,
                yaw,
                ..Controls::default()
            },
            Script::Keys {
                yaw,
                forward,
                back,
                left,
                right,
                sprint,
                jump,
            } => Controls {
                forward,
                back,
                left,
                right,
                sprint,
                jump,
                yaw,
                ..Controls::default()
            },
            Script::Crouch => Controls {
                sneak: true,
                ..Controls::default()
            },
            Script::Still
            | Script::DigDown { .. }
            | Script::Craft(_)
            | Script::Eat { .. }
            | Script::Smelt { .. }
            | Script::Chest { .. }
            | Script::Light { .. }
            | Script::Burrow(_) => Controls::default(),
            // >>> crit (74): `steer` reads the world for these.
            Script::Crit { .. } => Controls::default(),
            Script::Boat { mode } => mode.controls(tick),
            // <<< crit (74)
            Script::Break { dx, dy, dz, .. } => {
                // Look at the block's middle from the eye (feet + 1.62, the cell's middle).
                let (fx, fy, fz) = (
                    f64::from(dx),
                    f64::from(dy) + 0.5 - physics::EYE_HEIGHT,
                    f64::from(dz),
                );
                Controls {
                    yaw: (-fx).atan2(fz).to_degrees(),
                    pitch: Some((-fy.atan2(fx.hypot(fz)).to_degrees()) as f32),
                    ..Controls::default()
                }
            }
            Script::Fetch { .. } => Controls {
                pitch: Some(EYE_PITCH),
                ..Controls::default()
            },
            Script::Crystal { .. } | Script::Dragon { .. } => Controls::default(),
            // >>> E8
            Script::Bow { .. } | Script::BowMob { .. } => Controls::default(),
            // <<< E8
            Script::Barter { .. } | Script::BarterAuto { .. } => Controls::default(), // barter (82)
            Script::Clutch { yaw, walk, .. } | Script::Pour { yaw, walk, .. } => Controls {
                forward: tick < walk,
                yaw,
                pitch: Some(90.0),
                ..Controls::default()
            },
            // >>> food (78)
            Script::Fish { yaw, pitch, .. } => Controls {
                yaw,
                pitch: Some(pitch),
                ..Controls::default()
            },
            // <<< food (78)
            Script::Use { yaw, pitch, .. } => Controls {
                yaw,
                pitch: Some(pitch),
                ..Controls::default()
            },
            Script::Attack { yaw, .. } => Controls {
                forward: false,
                jump: false,
                sneak: false,
                yaw,
                pitch: None,
                sprint: false,
                ..Controls::default()
            },
        }
    }

    /// What the script does to the world this tick, read from what the world holds.
    pub fn acts(self, tick: u64, w: &World) -> Vec<Act> {
        match self {
            // >>> crit (74)
            Script::Crit { mode } => crit_acts(mode, tick, w),
            Script::Boat { mode } => mode.acts(tick, w), // boats (73)
            // <<< crit (74)
            Script::Burrow(mode) => burrow_acts(mode, tick, w),
            Script::Barter { at, how } => barter_acts(w, tick, at, how), // barter (82)
            Script::BarterAuto { at } => barter_acts(w, tick, at, barter_auto_how(w)), // barter (82)
            Script::Crystal { every } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                if tick % every.max(1) != every.max(1) - 1 {
                    return Vec::new();
                }
                let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
                match nearest_of(w, data::EntityKind::EndCrystal, body.pos) {
                    Some((id, at))
                        if eye_to(eye, at, CRYSTAL_HALF, CRYSTAL_HEIGHT) <= STRIKE_REACH =>
                    {
                        vec![Act::Attack { entity: id }, Act::Swing]
                    }
                    _ => Vec::new(),
                }
            }
            Script::Dragon { every, part } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                if tick % every.max(1) != every.max(1) - 1 {
                    return Vec::new();
                }
                match nearest_of(w, data::EntityKind::EnderDragon, body.pos) {
                    Some((id, _)) => vec![Act::Attack { entity: id + part }, Act::Swing],
                    None => Vec::new(),
                }
            }
            // >>> E8
            Script::Bow { at } | Script::BowMob { at } => {
                if tick == at {
                    vec![Act::UseItem]
                } else if tick == at + plan::bow::DRAW_HOLD {
                    vec![Act::ReleaseUse]
                } else {
                    Vec::new()
                }
            }
            // <<< E8
            Script::Clutch { walk, above, .. } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                // Every tick until the held water bucket is poured: a use the server's look does
                // not carry to a block (beyond its 4.5 reach, from where it last heard the
                // player) does nothing, and the next tick tries again.
                let held = w.inventory.slots.get(&(36 + i16::from(w.held)));
                let full = held.is_some_and(|(k, _)| *k == data::ItemKind::WaterBucket);
                let falling = !body.on_ground && tick >= walk && full;
                match ground_under(w, body.pos) {
                    Some(g) if falling && body.pos[1] - g <= above => vec![Act::UseItem],
                    _ => Vec::new(),
                }
            }
            Script::Pour { walk, before, .. } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                let held = w.inventory.slots.get(&(36 + i16::from(w.held)));
                let full = held.is_some_and(|(k, _)| *k == data::ItemKind::WaterBucket);
                let Some(g) = ground_under(w, body.pos) else {
                    return Vec::new();
                };
                if body.on_ground || tick < walk || !full {
                    return Vec::new();
                }
                let pour = if before == 0 {
                    // The move just made was the velocity before this tick's gravity and drag.
                    let last = body.vel[1] / physics::VERTICAL_DRAG + physics::GRAVITY;
                    let eye = body.pos[1] + physics::EYE_HEIGHT - g;
                    eye <= USE_REACH && eye - last > USE_REACH
                } else {
                    ticks_to_land(body.pos[1], body.vel[1], g) == Some(before)
                };
                if pour { vec![Act::UseItem] } else { Vec::new() }
            }
            Script::Break { finish, dx, dy, dz } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                let pos = world::BlockPos::new(
                    body.pos[0].floor() as i32 + dx,
                    (body.pos[1] + 0.01).floor() as i32 + dy,
                    body.pos[2].floor() as i32 + dz,
                );
                let step = match tick {
                    0 => DigStep::Start,
                    t if t == finish => DigStep::Finish,
                    _ => return Vec::new(),
                };
                vec![Act::Dig {
                    step,
                    pos,
                    face: face_toward(dx, dy, dz),
                }]
            }
            Script::DigDown { finish } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                // The block under the feet (y a hair under the top of the block stood on).
                let pos = world::BlockPos::new(
                    body.pos[0].floor() as i32,
                    (body.pos[1] - 0.01).floor() as i32,
                    body.pos[2].floor() as i32,
                );
                let step = match tick {
                    0 => DigStep::Start,
                    t if t == finish => DigStep::Finish,
                    _ => return Vec::new(),
                };
                vec![Act::Dig { step, pos, face: 1 }]
            }
            Script::Smelt { take } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                let (fx, fy, fz) = (
                    body.pos[0].floor() as i32,
                    (body.pos[1] + 0.01).floor() as i32,
                    body.pos[2].floor() as i32,
                );
                // The furnace menu: the hotbar at 30-38 (window 0's 36-44).
                const LOAD: [(i16, i8, i32); 4] = [(32, 0, 0), (1, 0, 0), (31, 0, 0), (0, 0, 0)];
                let sent = usize::try_from(w.clicks_sent).unwrap_or(usize::MAX);
                match (w.sequence_sent, &w.window, w.click.is_none()) {
                    (0, None, _) => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy - 1, fz),
                        face: 1,
                    }],
                    (1, None, _) if sent == 0 && tick >= 5 => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy, fz),
                        face: 4,
                    }],
                    (_, Some(_), true) => match LOAD.get(sent) {
                        Some(&(slot, button, mode)) => vec![Act::Click { slot, button, mode }],
                        None if sent == LOAD.len() && tick >= take => vec![Act::Click {
                            slot: 2,
                            button: 0,
                            mode: 1,
                        }],
                        None if sent > LOAD.len() => vec![Act::CloseWindow],
                        None => Vec::new(),
                    },
                    (_, _, _) => Vec::new(),
                }
            }
            Script::Chest { stash, fetch } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                let (fx, fy, fz) = (
                    body.pos[0].floor() as i32,
                    (body.pos[1] + 0.01).floor() as i32,
                    body.pos[2].floor() as i32,
                );
                let sent = w.clicks_sent;
                let (stash, fetch) = (u64::from(stash), u64::from(fetch));
                match (w.sequence_sent, &w.window, w.click.is_none()) {
                    (0, None, _) => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy - 1, fz),
                        face: 1,
                    }],
                    (1, None, _) if sent == 0 && tick >= 5 => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy, fz),
                        face: 4,
                    }],
                    (_, Some(win), true) => {
                        // A chest's window: its 27 (or 54) slots, then the inventory's 36.
                        let own = (win.size - 36).max(0);
                        let first = |range: std::ops::Range<i16>| {
                            win.slots.range(range).map(|(s, _)| *s).next()
                        };
                        let slot = if sent < stash {
                            first(own..win.size)
                        } else if sent < stash + fetch {
                            first(0..own)
                        } else {
                            None
                        };
                        match slot {
                            Some(slot) => vec![Act::Click {
                                slot,
                                button: 0,
                                mode: 1,
                            }],
                            None => vec![Act::CloseWindow],
                        }
                    }
                    (_, _, _) => Vec::new(),
                }
            }
            Script::Craft(c) if c.at_table() => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                let (fx, fy, fz) = (
                    body.pos[0].floor() as i32,
                    (body.pos[1] + 0.01).floor() as i32,
                    body.pos[2].floor() as i32,
                );
                let sent = usize::try_from(w.clicks_sent).unwrap_or(usize::MAX);
                let clicks = c.clicks();
                match (w.sequence_sent, &w.window, w.click.is_none()) {
                    // Place the held table on the block east of the feet, then open it.
                    (0, None, _) => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy - 1, fz),
                        face: 1,
                    }],
                    (1, None, _) if sent == 0 && tick >= 5 => vec![Act::UseOn {
                        pos: world::BlockPos::new(fx + 1, fy, fz),
                        face: 4,
                    }],
                    (_, Some(_), true) => match clicks.get(sent) {
                        Some(&(slot, button, mode)) => vec![Act::Click { slot, button, mode }],
                        None => vec![Act::CloseWindow],
                    },
                    (_, _, _) => Vec::new(),
                }
            }
            Script::Craft(c) => {
                let sent = usize::try_from(w.clicks_sent).unwrap_or(usize::MAX);
                match (w.click.is_none(), c.clicks().get(sent)) {
                    (true, Some(&(slot, button, mode))) => vec![Act::Click { slot, button, mode }],
                    (_, _) => Vec::new(),
                }
            }
            Script::Attack { every, .. } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                if tick % every.max(1) != every.max(1) - 1 {
                    return Vec::new();
                }
                let near = w
                    .entities
                    .iter()
                    // Mobs only, never a player: the server kicks a client that attacks an
                    // item or an experience orb (`invalid_entity_attacked`), and a kill drops one.
                    .filter(|(_, e)| {
                        !e.dead
                            && e.kind != data::EntityKind::Player
                            && data::generated::mobs::MOBS
                                .iter()
                                .any(|m| m.entity == e.kind)
                    })
                    .map(|(id, e)| {
                        let d = (0..3)
                            .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                            .sum::<f64>();
                        (d, *id)
                    })
                    // Only at the summon spot (two blocks east of the feet): a passive animal that
                    // wanders by later is not the row's (a runner's cow row struck three).
                    .filter(|(d, _)| *d <= 6.25)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                near.map(|(_, id)| vec![Act::Attack { entity: id }])
                    .unwrap_or_default()
            }
            // >>> food (78)
            Script::Fish { at, .. } => {
                let bite = w
                    .own_bobber()
                    .filter(|(id, e)| e.bobber.is_some_and(|b| b.biting) && !w.reeled(*id));
                if tick == at || (tick > at && bite.is_some()) {
                    vec![Act::UseItem]
                } else {
                    Vec::new()
                }
            }
            // <<< food (78)
            Script::Eat { at } | Script::Use { at, .. } | Script::Fetch { at, .. } => {
                if tick == at {
                    vec![Act::UseItem]
                } else {
                    Vec::new()
                }
            }
            Script::Light {
                at,
                dx,
                dy,
                dz,
                face,
            } => {
                let Some(body) = w.body else {
                    return Vec::new();
                };
                if tick != at {
                    return Vec::new();
                }
                let (fx, fy, fz) = (
                    body.pos[0].floor() as i32,
                    (body.pos[1] + 0.01).floor() as i32,
                    body.pos[2].floor() as i32,
                );
                vec![Act::UseOn {
                    pos: world::BlockPos::new(fx + dx, fy + dy, fz + dz),
                    face,
                }]
            }
            Script::WalkSquare
            | Script::Straight { .. }
            | Script::JumpForward { .. }
            | Script::SneakForward { .. }
            | Script::SprintForward { .. }
            | Script::Keys { .. }
            | Script::Crouch
            | Script::Still => Vec::new(),
        }
    }

    /// The name a case and a flag use: `square`, `straight:90`, `jump:180`, `still`.
    pub fn name(self) -> String {
        match self {
            Script::WalkSquare => "square".to_owned(),
            Script::Straight { yaw } => format!("straight:{yaw}"),
            Script::JumpForward { yaw } => format!("jump:{yaw}"),
            Script::Still => "still".to_owned(),
            Script::SneakForward { yaw } => format!("sneak:{yaw}"),
            Script::SprintForward { yaw, jump, from } => {
                let verb = if jump { "sprintjump" } else { "sprint" };
                if from == 0 {
                    format!("{verb}:{yaw}")
                } else {
                    format!("{verb}:{yaw}:{from}")
                }
            }
            Script::Keys {
                yaw,
                forward,
                back,
                left,
                right,
                sprint,
                jump,
            } => {
                let keys: String = [
                    (forward, 'f'),
                    (back, 'b'),
                    (left, 'l'),
                    (right, 'r'),
                    (sprint, 's'),
                    (jump, 'j'),
                ]
                .iter()
                .filter(|(held, _)| *held)
                .map(|(_, c)| *c)
                .collect();
                format!("keys:{keys}:{yaw}")
            }
            Script::Crouch => "crouch".to_owned(),
            Script::DigDown { finish } => format!("dig:{finish}"),
            Script::Craft(c) => format!("craft:{}", c.name()),
            Script::Attack { every, yaw } => format!("attack:{every}:{yaw}"),
            Script::Eat { at } => format!("eat:{at}"),
            Script::Smelt { take } => format!("smelt:{take}"),
            Script::Chest { stash, fetch } => format!("chest:{stash}:{fetch}"),
            Script::Use { at, yaw, pitch } => format!("use:{at}:{yaw}:{pitch}"),
            // >>> food (78)
            Script::Fish { at, yaw, pitch } => format!("fish:{at}:{yaw}:{pitch}"),
            // <<< food (78)
            Script::Light {
                at,
                dx,
                dy,
                dz,
                face,
            } => format!("light:{at}:{dx}:{dy}:{dz}:{face}"),
            Script::Burrow(mode) => format!("burrow:{}", mode.name()),
            Script::Fetch { at, .. } => format!("fetch:{at}"),
            Script::Break { finish, dx, dy, dz } => format!("break:{finish}:{dx}:{dy}:{dz}"),
            Script::Crystal { every } => format!("crystal:{every}"),
            Script::Dragon { every, part } => format!("dragon:{every}:{part}"),
            Script::Clutch { yaw, walk, above } => format!("clutch:{yaw}:{walk}:{above}"),
            Script::Pour { yaw, walk, before } => format!("pour:{yaw}:{walk}:{before}"),
            // >>> E8
            Script::Bow { at } => format!("bow:{at}"),
            Script::BowMob { at } => format!("bowmob:{at}"),
            // <<< E8
            // >>> barter (82)
            Script::Barter { at, how } => format!(
                "barter:{at}:{}",
                match how {
                    plan::give::How::Hand => "hand",
                    plan::give::How::Drop => "drop",
                }
            ),
            Script::BarterAuto { at } => format!("barter:{at}:auto"),
            // <<< barter
            // >>> crit (74)
            Script::Crit { mode } => format!("crit:{}", mode.name()),
            Script::Boat { mode } => format!("boat:{}", mode.name()), // boats (73)
                                                                      // <<< crit (74)
        }
    }

    pub fn parse(s: &str) -> Option<Script> {
        let (head, yaw) = match s.split_once(':') {
            Some((h, y)) => (h, y.parse::<f64>().ok()),
            None => (s, None),
        };
        match (head, yaw) {
            ("square", None) => Some(Script::WalkSquare),
            ("still", None) => Some(Script::Still),
            ("straight", Some(yaw)) => Some(Script::Straight { yaw }),
            ("jump", Some(yaw)) => Some(Script::JumpForward { yaw }),
            ("sneak", Some(yaw)) => Some(Script::SneakForward { yaw }),
            ("crouch", None) => Some(Script::Crouch),
            ("dig", Some(f)) if f >= 0.0 && f.fract() == 0.0 => {
                Some(Script::DigDown { finish: f as u64 })
            }
            _ => Self::parse_sprint(s)
                .or_else(|| Self::parse_keys(s))
                .or_else(|| Self::parse_use(s))
                .or_else(|| Self::parse_craft(s))
                // >>> crit (74)
                .or_else(|| Self::parse_crit(s))
                .or_else(|| Self::parse_boat(s)),
            // <<< crit (74)
        }
    }

    // >>> crit (74)
    /// `boat:<board|straight|turn|leave|pick>` (73).
    fn parse_boat(s: &str) -> Option<Script> {
        let mode = BoatMode::parse(s.strip_prefix("boat:")?)?;
        Some(Script::Boat { mode })
    }

    /// `crit:<plain|jump|sprint>`.
    fn parse_crit(s: &str) -> Option<Script> {
        let mode = CritMode::parse(s.strip_prefix("crit:")?)?;
        Some(Script::Crit { mode })
    }
    // <<< crit (74)

    /// `sprint:<yaw>[:<from>]`, `sprintjump:<yaw>[:<from>]`.
    fn parse_sprint(s: &str) -> Option<Script> {
        let (jump, rest) = match s.split_once(':')? {
            ("sprint", rest) => (false, rest),
            ("sprintjump", rest) => (true, rest),
            _ => return None,
        };
        let (yaw, from) = match rest.split_once(':') {
            Some((yaw, from)) => (yaw.parse().ok()?, from.parse().ok()?),
            None => (rest.parse().ok()?, 0),
        };
        Some(Script::SprintForward { yaw, jump, from })
    }

    /// `keys:<keys>:<yaw>`: `<keys>` one or more of `f b l r s j`, none twice.
    fn parse_keys(s: &str) -> Option<Script> {
        let (keys, yaw) = s.strip_prefix("keys:")?.split_once(':')?;
        let held = |c: char| keys.chars().filter(|k| *k == c).count();
        let known = keys.chars().all(|k| "fblrsj".contains(k));
        let once = "fblrsj".chars().all(|c| held(c) <= 1);
        if keys.is_empty() || !known || !once {
            return None;
        }
        Some(Script::Keys {
            yaw: yaw.parse().ok()?,
            forward: held('f') == 1,
            back: held('b') == 1,
            left: held('l') == 1,
            right: held('r') == 1,
            sprint: held('s') == 1,
            jump: held('j') == 1,
        })
    }

    fn parse_use(s: &str) -> Option<Script> {
        if let Some(rest) = s.strip_prefix("use:") {
            let mut p = rest.split(':');
            let at = p.next()?.parse().ok()?;
            let yaw = p.next()?.parse().ok()?;
            let pitch = p.next()?.parse().ok()?;
            return p.next().is_none().then_some(Script::Use { at, yaw, pitch });
        }
        // >>> food (78)
        if let Some(rest) = s.strip_prefix("fish:") {
            let mut p = rest.split(':');
            let at = p.next()?.parse().ok()?;
            let yaw = p.next()?.parse().ok()?;
            let pitch = p.next()?.parse().ok()?;
            return p
                .next()
                .is_none()
                .then_some(Script::Fish { at, yaw, pitch });
        }
        // <<< food (78)
        let rest = s.strip_prefix("light:")?;
        let v: Vec<&str> = rest.split(':').collect();
        let [at, dx, dy, dz, face] = v.as_slice() else {
            return None;
        };
        Some(Script::Light {
            at: at.parse().ok()?,
            dx: dx.parse().ok()?,
            dy: dy.parse().ok()?,
            dz: dz.parse().ok()?,
            face: face.parse().ok()?,
        })
    }

    fn parse_craft(s: &str) -> Option<Script> {
        if let Some(mode) = s.strip_prefix("burrow:") {
            return BurrowMode::parse(mode).map(Script::Burrow);
        }
        if let Some(rest) = s.strip_prefix("attack:") {
            let (every, yaw) = rest.split_once(':')?;
            return Some(Script::Attack {
                every: every.parse().ok()?,
                yaw: yaw.parse().ok()?,
            });
        }
        if let Some(take) = s.strip_prefix("smelt:") {
            return Some(Script::Smelt {
                take: take.parse().ok()?,
            });
        }
        if let Some(rest) = s.strip_prefix("chest:") {
            let (stash, fetch) = rest.split_once(':')?;
            return Some(Script::Chest {
                stash: stash.parse().ok()?,
                fetch: fetch.parse().ok()?,
            });
        }
        if let Some(rest) = s.strip_prefix("break:") {
            let v: Vec<&str> = rest.split(':').collect();
            let [finish, dx, dy, dz] = v.as_slice() else {
                return None;
            };
            return Some(Script::Break {
                finish: finish.parse().ok()?,
                dx: dx.parse().ok()?,
                dy: dy.parse().ok()?,
                dz: dz.parse().ok()?,
            });
        }
        if let Some(every) = s.strip_prefix("crystal:") {
            return Some(Script::Crystal {
                every: every.parse().ok()?,
            });
        }
        if let Some(rest) = s.strip_prefix("dragon:") {
            let (every, part) = rest.split_once(':')?;
            return Some(Script::Dragon {
                every: every.parse().ok()?,
                part: part.parse().ok()?,
            });
        }
        if let Some(rest) = s.strip_prefix("pour:") {
            let v: Vec<&str> = rest.split(':').collect();
            let [yaw, walk, before] = v.as_slice() else {
                return None;
            };
            return Some(Script::Pour {
                yaw: yaw.parse().ok()?,
                walk: walk.parse().ok()?,
                before: before.parse().ok()?,
            });
        }
        if let Some(rest) = s.strip_prefix("clutch:") {
            let v: Vec<&str> = rest.split(':').collect();
            let [yaw, walk, above] = v.as_slice() else {
                return None;
            };
            return Some(Script::Clutch {
                yaw: yaw.parse().ok()?,
                walk: walk.parse().ok()?,
                above: above.parse().ok()?,
            });
        }
        if let Some(at) = s.strip_prefix("fetch:") {
            return Some(Script::Fetch {
                at: at.parse().ok()?,
                home: None,
            });
        }
        // >>> barter (82)
        if let Some(rest) = s.strip_prefix("barter:") {
            let (at, how) = rest.split_once(':')?;
            let how = match how {
                "hand" => plan::give::How::Hand,
                "drop" => plan::give::How::Drop,
                "auto" => {
                    return Some(Script::BarterAuto {
                        at: at.parse().ok()?,
                    });
                }
                _ => return None,
            };
            return Some(Script::Barter {
                at: at.parse().ok()?,
                how,
            });
        }
        // <<< barter
        // >>> E8
        if let Some(at) = s.strip_prefix("bowmob:") {
            return Some(Script::BowMob {
                at: at.parse().ok()?,
            });
        }
        if let Some(at) = s.strip_prefix("bow:") {
            return Some(Script::Bow {
                at: at.parse().ok()?,
            });
        }
        // <<< E8
        if let Some(at) = s.strip_prefix("eat:") {
            return Some(Script::Eat {
                at: at.parse().ok()?,
            });
        }
        match s {
            "craft:planks" => Some(Script::Craft(Craft::Planks)),
            "craft:sticks" => Some(Script::Craft(Craft::Sticks)),
            "craft:table" => Some(Script::Craft(Craft::Table)),
            "craft:wooden_pickaxe" => Some(Script::Craft(Craft::WoodenPickaxe)),
            "craft:stone_tools" => Some(Script::Craft(Craft::StoneTools)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_back() {
        for s in [
            Script::WalkSquare,
            Script::Still,
            Script::Straight { yaw: 90.0 },
            Script::JumpForward { yaw: -45.0 },
            Script::SneakForward { yaw: 90.0 },
            Script::SprintForward {
                yaw: 0.0,
                jump: false,
                from: 0,
            },
            Script::SprintForward {
                yaw: 180.0,
                jump: false,
                from: 100,
            },
            Script::SprintForward {
                yaw: -90.0,
                jump: true,
                from: 0,
            },
            Script::Crouch,
            // >>> crit (74)
            Script::Crit {
                mode: CritMode::Plain,
            },
            Script::Crit {
                mode: CritMode::Jump,
            },
            Script::Crit {
                mode: CritMode::Sprint,
            },
            // <<< crit (74)
            Script::DigDown { finish: 30 },
            Script::Craft(Craft::Planks),
            Script::Craft(Craft::Sticks),
            Script::Craft(Craft::Table),
            Script::Craft(Craft::WoodenPickaxe),
            Script::Craft(Craft::StoneTools),
            Script::Attack {
                every: 13,
                yaw: 270.0,
            },
            Script::Eat { at: 220 },
            Script::Smelt { take: 460 },
            Script::Chest { stash: 4, fetch: 2 },
            Script::Burrow(BurrowMode::Hold),
            Script::Burrow(BurrowMode::Strike),
            Script::Burrow(BurrowMode::Eye),
            Script::Burrow(BurrowMode::Near),
            Script::Fetch { at: 20, home: None },
            Script::Break {
                finish: 9,
                dx: 1,
                dy: 0,
                dz: 0,
            },
            Script::Crystal { every: 14 },
            Script::Dragon { every: 14, part: 1 },
            Script::Clutch {
                yaw: 90.0,
                walk: 6,
                above: 3.5,
            },
            Script::Pour {
                yaw: 270.0,
                walk: 5,
                before: 3,
            },
            Script::Bow { at: 10 },
            // >>> barter (82)
            Script::Barter {
                at: 20,
                how: plan::give::How::Hand,
            },
            Script::Barter {
                at: 20,
                how: plan::give::How::Drop,
            },
            Script::BarterAuto { at: 20 },
            // <<< barter
            Script::BowMob { at: 30 },
            Script::Keys {
                yaw: 90.0,
                forward: false,
                back: true,
                left: false,
                right: false,
                sprint: false,
                jump: false,
            },
            Script::Keys {
                yaw: 0.0,
                forward: true,
                back: false,
                left: true,
                right: false,
                sprint: true,
                jump: false,
            },
            Script::Keys {
                yaw: 90.0,
                forward: true,
                back: false,
                left: false,
                right: false,
                sprint: false,
                jump: true,
            },
        ] {
            assert_eq!(Script::parse(&s.name()), Some(s));
        }
        assert_eq!(Script::parse("straight"), None);
    }

    #[test]
    fn keys_name_their_keys_once_each() {
        assert_eq!(
            Script::parse("keys:lf:0").map(Script::name),
            Some("keys:fl:0".to_owned())
        );
        let held = Script::parse("keys:r:180").map(|s| s.controls(7));
        assert_eq!(
            held,
            Some(Controls {
                right: true,
                yaw: 180.0,
                ..Controls::default()
            })
        );
        assert_eq!(
            Script::parse("keys:jf:90").map(Script::name),
            Some("keys:fj:90".to_owned())
        );
        for bad in [
            "keys::0",
            "keys:ff:0",
            "keys:jj:0",
            "keys:x:0",
            "keys:b",
            "keys:b:west",
        ] {
            assert_eq!(Script::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_fall_lands_on_the_tick_its_moves_reach_the_ground() {
        // Falling 1 a tick from 1 over the ground: the next move lands.
        assert_eq!(super::ticks_to_land(1.0, -1.0, 0.0), Some(1));
        // From 2: the first move to 1, the second (1.0584 with gravity and drag) past 0.
        assert_eq!(super::ticks_to_land(2.0, -1.0, 0.0), Some(2));
        // From rest 21 up (e06): moves of 0, 0.0784, 0.155, ...; the 26th passes the ground.
        assert_eq!(super::ticks_to_land(21.0, 0.0, 0.0), Some(26));
    }

    // >>> food (78)
    #[test]
    fn fish_casts_then_reels_once_on_its_own_bite() {
        use protocol::S2c;
        use protocol::metadata::MetaValue;
        use world::Event;
        let s = Script::Fish {
            at: 20,
            yaw: 270.0,
            pitch: 10.0,
        };
        assert_eq!(Script::parse(&s.name()), Some(s));
        let mut w = World::new();
        w.step(&Event::Packet(S2c::Login {
            entity_id: 7,
            view_distance: 8,
            simulation_distance: 3,
            dimension_type: 0,
            dimension: "minecraft:overworld".to_owned(),
            game_type: 0,
        }));
        w.step(&Event::Packet(S2c::ContainerSetSlot {
            window: 0,
            state_id: 1,
            slot: 36,
            item: protocol::slot::Slot::item(data::ItemKind::FishingRod.id(), 1),
        }));
        assert!(s.acts(19, &w).is_empty());
        assert_eq!(s.acts(20, &w), vec![Act::UseItem]);
        w.step(&Event::Act(Act::UseItem));
        w.step(&Event::Packet(S2c::AddFishingHook {
            id: 31,
            uuid: [1; 16],
            x: 4.5,
            y: 62.0,
            z: 0.5,
            velocity: [0.0; 3],
            owner: 7,
        }));
        assert!(s.acts(21, &w).is_empty(), "no bite yet");
        w.step(&Event::Packet(S2c::SetEntityData {
            id: 31,
            entries: vec![(world::BOBBER_BITING, MetaValue::Bool(true))],
        }));
        assert_eq!(s.acts(300, &w), vec![Act::UseItem]);
        w.step(&Event::Act(Act::UseItem));
        // The bobber still shows its bite until the server's removal comes: no second use.
        assert!(s.acts(301, &w).is_empty());
        assert_eq!((w.rod_casts, w.rod_reels), (1, 1));
    }
    // <<< food (78)
}
