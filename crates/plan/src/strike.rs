//! Issue 74: when a strike is a critical one (docs/problems/crits.md, config/crit.toml).
//!
//! A blow struck while the body falls (`Player.attack`'s crit test: fallen more than 0, not on
//! the ground, not climbing, not in water, not blind, not riding, not sprinting, a living target,
//! the charge over 0.9) deals half as much again. `when` says, for one tick of a fight, whether
//! to jump now, to strike now (and whether that strike is a critical one, or why not) or to wait.
//!
//! The server judges an attack against the body of the last move it was sent: the bot sends a
//! tick's acts before that tick's move (`bot::lockstep`, `Event::Act` before `Event::Tick`), so a
//! strike sent now is judged against `body`, the body as it stands now, and one sent `k` ticks on
//! against the body `k` steps on. The jump's arc is the physics' own prediction in this world, so
//! a ceiling cuts it where the real one would.
//!
//! Pure: the world, the body and the rules in, a choice out; the caller notes it in the ledger
//! (`Strike::note`).

use data::ItemKind;
use physics::{Aabb, Body, Controls};
use serde::Deserialize;
use world::World;

/// The rules, compiled in (an edit needs a rebuild).
pub const CRIT_TOML: &str = include_str!("../../../config/crit.toml");

/// config/crit.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CritRules {
    /// The damage of a critical blow over a plain one.
    pub multiplier: f64,
    /// The charge a critical blow needs to be over.
    pub strength_above: f64,
    /// The fall a critical blow needs to be over.
    pub fall_above: f64,
    /// The rise a jump must get before the head meets a ceiling, else it is not taken.
    pub min_rise: f64,
    /// Ticks a ready swing waits in the air for a falling tick in reach.
    pub wait_ticks: u64,
    /// Ticks of the arc predicted (a jump leaves the ground for about 12).
    pub arc_ticks: u64,
    /// The effect that forbids a critical blow, by its registry name.
    pub blind_effect: String,
    /// The block tag a body climbs in (`LivingEntity.onClimbable`).
    pub climbable_tag: String,
    /// Kinds never jumped at (the creeper: never fought).
    pub never_jump_at: Vec<String>,
    /// Hostile mobs within reach (the target among them) at which no jump is taken.
    pub crowd: usize,
    /// Blocks a blow's knockback carries a body in the air.
    pub knock_reach: f64,
    /// The deepest drop a body falls without harm.
    pub safe_drop: i32,
    /// Ticks between a melee mob's blows.
    pub foe_attack_every: u64,
    /// A `never_jump_at` kind within this of the feet cancels any crit and its wait.
    pub never_jump_within: f64,
}

impl CritRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/crit.toml: {e}"))
    }

    /// The compiled-in rules.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(CRIT_TOML)
    }
}

/// What is struck: its box (feet centre, half width, height), whether it is a living entity (an
/// end crystal is not: no blow on it is ever critical), and whether it is the dragon or one of its
/// parts (no crit is worth a jump there: probe 46206137280), and its kind (a creeper is never
/// fought, so never jumped at).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub pos: [f64; 3],
    pub half_width: f64,
    pub height: f64,
    pub living: bool,
    pub dragon: bool,
    pub kind: Option<data::EntityKind>,
}

impl Target {
    /// An entity of `kind` (with `part`, one of the dragon's parts, struck by its own id). Living
    /// is what the game gives attributes to (`data::generated::mobs::MOBS`). The dragon's parts
    /// are `EnderDragonPart extends Entity`, never critical (`canCriticalAttack`: the target a
    /// `LivingEntity`); a crit on the dragon's own id is a living one, but `EnderDragon.hurtServer`
    /// gives it to the body part, a quarter and one: 9 / 4 + 1 = 3.25 with an iron sword, under
    /// the head's plain 6. So for the dragon, part or id, the helper never jumps.
    pub fn of(
        kind: data::EntityKind,
        part: bool,
        pos: [f64; 3],
        half_width: f64,
        height: f64,
    ) -> Self {
        Self {
            pos,
            half_width,
            height,
            living: !part && data::generated::mobs::MOBS.iter().any(|m| m.entity == kind),
            dragon: kind == data::EntityKind::EnderDragon,
            kind: Some(kind),
        }
    }

    /// The distance from `eye` to the target's box.
    pub fn reach_from(&self, eye: [f64; 3]) -> f64 {
        let axis = |e: f64, lo: f64, hi: f64| (lo - e).max(0.0).max(e - hi);
        let d = [
            axis(
                eye[0],
                self.pos[0] - self.half_width,
                self.pos[0] + self.half_width,
            ),
            axis(eye[1], self.pos[1], self.pos[1] + self.height),
            axis(
                eye[2],
                self.pos[2] - self.half_width,
                self.pos[2] + self.half_width,
            ),
        ];
        d.iter().map(|v| v * v).sum::<f64>().sqrt()
    }
}

/// The weapon's charge: what is held, and the ticks until a full swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub item: Option<ItemKind>,
    /// Ticks until the swing is fully charged; 0 when it is.
    pub due: u64,
}

impl Weapon {
    /// The held item, and its charge from the last swing at `last_swing` (the callers' own pacing:
    /// `20 / (4 + speed)` ticks scaled by the slowdown, plus one).
    pub fn of(w: &World, last_swing: Option<u64>, tick: u64) -> Self {
        let ready = (crate::hunt::swing_ticks(w) * crate::dig::slowdown(w)).ceil() as u64 + 1;
        let due = last_swing.map_or(0, |t| (t + ready).saturating_sub(tick));
        Self {
            item: crate::dig::held_item(w),
            due,
        }
    }
}

/// When the foe's next melee blow can land, as the caller has seen its swings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoeNext {
    /// The foe deals no melee blow (a shooter's fight, a mob with no AI).
    NotMelee,
    /// A melee foe whose swing has not been seen yet: the first blow is taken on the ground.
    Unknown,
    /// A melee foe whose next blow can land in this many ticks (0: now).
    Due(u64),
}

/// What the strike must keep clear of, and its reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guard<'a> {
    /// At or under this health no jump is taken: a crit is never taken under danger health.
    pub danger_health: f32,
    /// Boxes the body must never rise into (the dragon's head and neck blow boxes).
    pub blow: &'a [Aabb],
    /// The strike's reach from the eye to the target's box.
    pub reach: f64,
    /// The foe's next melee blow: a jump goes only when it cannot land while the body is in the
    /// air (an airborne body takes the blow's knock whole; crits wall 1).
    pub foe_next: FoeNext,
}

/// Why a strike is a plain one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plain {
    /// At or under the danger line.
    Danger,
    /// A jump here would meet a ceiling before `min_rise`.
    Ceiling,
    /// A fall beside the feet (`defend::edge`): a jump could carry the body off it.
    Edge,
    /// A jump would raise the body into a blow box.
    BlowBox,
    /// In water.
    Water,
    /// On a ladder, vine or scaffolding.
    Climbing,
    /// Sprinting: a sprint hit is never a critical one.
    Sprinting,
    /// Blind.
    Blind,
    /// The target is no living entity (an end crystal).
    NotLiving,
    /// The dragon, part or id: a part never crits, and a crit on its id lands on its body
    /// for less than a plain blow on its head.
    Dragon,
    /// A melee foe's next blow could land while the body is in the air, or none of its swings
    /// has been seen yet.
    FoeDue,
    /// The caller struck plain after a charged swing waited too long for its fall.
    Waited,
    /// The caller has crits off (a shooter's fight without `shooter_crit`).
    Off,
    /// A `never_jump_at` kind (a creeper) within `never_jump_within` of the body: no jump and no
    /// wait for a fall while one is near (a retreat may be called for at any tick).
    CreeperNear,
    /// A kind never jumped at (`never_jump_at`: the creeper, never fought).
    NeverFight,
    /// `crowd` hostile mobs or more within reach: a jump commits the body to its arc.
    Crowd,
    /// The jump's rise would carry the target out of reach before its fall.
    LeavesReach,
    /// No tick of the arc falls with the target in reach.
    NoFall,
}

impl Plain {
    pub fn name(self) -> &'static str {
        match self {
            Plain::Danger => "danger health",
            Plain::Ceiling => "ceiling",
            Plain::Edge => "edge",
            Plain::BlowBox => "blow box",
            Plain::Water => "in water",
            Plain::Climbing => "climbing",
            Plain::Sprinting => "sprinting",
            Plain::Blind => "blind",
            Plain::NotLiving => "not living",
            Plain::Dragon => "dragon",
            Plain::FoeDue => "foe's attack due",
            Plain::Waited => "waited for the fall",
            Plain::Off => "crits off",
            Plain::CreeperNear => "creeper near",
            Plain::NeverFight => "never fought",
            Plain::Crowd => "foes in reach",
            Plain::LeavesReach => "out of reach on the rise",
            Plain::NoFall => "no fall in reach",
        }
    }
}

/// A blow struck now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    Crit,
    Plain(Plain),
}

/// Why no blow now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The swing is not yet charged.
    Charging,
    /// In the air, a falling tick in reach is coming within `wait_ticks`.
    Falling,
    /// The target is out of reach.
    OutOfReach,
}

/// One tick's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    /// Press jump this tick: the arc falls in reach once the swing is charged.
    Jump,
    /// Strike now.
    Hit(Blow),
    /// Neither.
    Wait(Hold),
}

impl Strike {
    /// The ledger line of a blow struck: `strike crit` or `strike plain: <reason>`.
    pub fn note(self) -> Option<String> {
        match self {
            Strike::Hit(Blow::Crit) => Some("strike crit".to_owned()),
            Strike::Hit(Blow::Plain(p)) => Some(format!("strike plain: {}", p.name())),
            Strike::Jump | Strike::Wait(_) => None,
        }
    }
}

/// Is the body in a climbable block (its feet cell's, `LivingEntity.onClimbable`)?
fn climbing(w: &World, rules: &CritRules, pos: [f64; 3]) -> bool {
    let at = world::BlockPos::containing(pos[0], pos[1], pos[2]);
    let tag = data::generated::tags::block_tag(&rules.climbable_tag).unwrap_or(&[]);
    w.block_at(at).is_some_and(|k| tag.contains(&k))
}

fn blind(w: &World, rules: &CritRules) -> bool {
    w.player
        .effects
        .get(&rules.blind_effect)
        .is_some_and(|(_, until)| *until > w.session.server_ticks)
}

/// Live hostile mobs (category monster) whose box is within the strike's reach of the eye, each
/// taken as a zombie-sized box (0.3 half width, 1.95 high): the target is one of them.
fn foes_in_reach(w: &World, body: &Body, guard: &Guard) -> usize {
    let eye = eye(body);
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && data::generated::mobs::mob(e.kind)
                    .is_some_and(|m| m.category == data::generated::mobs::MobCategory::Monster)
        })
        .filter(|e| {
            Target {
                pos: e.pos,
                half_width: 0.3,
                height: 1.95,
                living: true,
                dragon: false,
                kind: Some(e.kind),
            }
            .reach_from(eye)
                <= guard.reach
        })
        .count()
}

/// The blow refused whatever the arc: the conditions of the body, the target and the health.
fn refused(
    w: &World,
    body: &Body,
    target: &Target,
    guard: &Guard,
    rules: &CritRules,
) -> Option<Plain> {
    if target.dragon {
        return Some(Plain::Dragon);
    }
    if !target.living {
        return Some(Plain::NotLiving);
    }
    if target.kind.is_some_and(|k| {
        rules
            .never_jump_at
            .iter()
            .any(|n| data::EntityKind::from_name(n) == Some(k))
    }) {
        return Some(Plain::NeverFight);
    }
    if w.entities.values().any(|e| {
        !e.dead
            && rules
                .never_jump_at
                .iter()
                .any(|n| data::EntityKind::from_name(n) == Some(e.kind))
            && (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
                <= rules.never_jump_within
    }) {
        return Some(Plain::CreeperNear);
    }
    if w.player.health.is_some_and(|h| h <= guard.danger_health) {
        return Some(Plain::Danger);
    }
    if foes_in_reach(w, body, guard) >= rules.crowd {
        return Some(Plain::Crowd);
    }
    if blind(w, rules) {
        return Some(Plain::Blind);
    }
    if body.in_water {
        return Some(Plain::Water);
    }
    if climbing(w, rules, body.pos) {
        return Some(Plain::Climbing);
    }
    if body.sprinting {
        return Some(Plain::Sprinting);
    }
    None
}

/// Would the server, sent a strike against `b`, make it critical (the body's part of the test)
/// with the target in reach?
fn falls_in_reach(w: &World, b: &Body, target: &Target, guard: &Guard, rules: &CritRules) -> bool {
    falling(w, b, rules) && target.reach_from(eye(b)) <= guard.reach
}

/// Would the server, sent a strike against body `b`, find it falling as a critical blow needs
/// (`canCriticalAttack`'s part of the body, the sprint aside): fallen, off the ground, its last
/// move down, not in water, not climbing.
pub fn falling(w: &World, b: &Body, rules: &CritRules) -> bool {
    !b.on_ground
        && b.fall_distance > rules.fall_above
        && moved_down(b)
        && !b.in_water
        && !climbing(w, rules, b.pos)
}

/// Was the body's last move down? The server resets its fall on any move up
/// (`handleMovePlayer`: `dy > 0` then `resetFallDistance`), and the physics' own fall does not.
/// In air the velocity after a move is `(vy - GRAVITY) x VERTICAL_DRAG`, so the move's `vy` was
/// under 0 exactly when the velocity after it is under `-GRAVITY x VERTICAL_DRAG`.
fn moved_down(b: &Body) -> bool {
    b.vel[1] < -physics::GRAVITY * physics::VERTICAL_DRAG
}

fn eye(b: &Body) -> [f64; 3] {
    [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]]
}

/// The body over the next `arc_ticks` ticks, jump pressed on the first when `jump`, nothing else
/// pressed: element `k - 1` is the body after `k` steps.
pub fn arc(w: &World, body: &Body, jump: bool, rules: &CritRules) -> Vec<Body> {
    let solid = |x, y, z| w.solid(x, y, z);
    let fluid = |x, y, z| w.fluid(x, y, z);
    let surface = |x, y, z| w.surface(x, y, z);
    let mut b = *body;
    (0..rules.arc_ticks)
        .map(|k| {
            let c = Controls {
                jump: jump && k == 0,
                ..Controls::default()
            };
            b = physics::step_on(&solid, &fluid, &surface, &b, &c);
            b
        })
        .collect()
}

fn meets(a: &Aabb, b: &Aabb) -> bool {
    (0..3).all(|i| a[i] < b[i + 3] && b[i] < a[i + 3])
}

/// Why a jump from here is not taken, if it is not: the arc's rise, the blow boxes, a fall beside
/// the feet.
fn jump_refused(
    w: &World,
    body: &Body,
    path: &[Body],
    guard: &Guard,
    rules: &CritRules,
) -> Option<Plain> {
    let top = path.iter().map(|b| b.pos[1]).fold(body.pos[1], f64::max);
    if top - body.pos[1] < rules.min_rise {
        return Some(Plain::Ceiling);
    }
    if path
        .iter()
        .any(|b| guard.blow.iter().any(|x| meets(&physics::aabb(b.pos), x)))
    {
        return Some(Plain::BlowBox);
    }
    if crate::defend::edge(w, crate::path::feet_cell(body.pos)) || knock_danger(w, body, rules) {
        return Some(Plain::Edge);
    }
    None
}

/// Is there lava, a void or a drop deeper than `safe_drop` within `knock_reach` of the feet? A
/// body in the air takes a blow's knockback whole (`LivingEntity.knockback`: no lift off the
/// ground, the horizontal push kept), so a jump beside any of these could end in it: on a bridge
/// over lava that is the death never planned. Read from blocks seen only (no X-ray): a cell never
/// seen counts as floor, as `defend::edge` reads it.
fn knock_danger(w: &World, body: &Body, rules: &CritRules) -> bool {
    let (fx, fy, fz) = crate::path::feet_cell(body.pos);
    let r = rules.knock_reach.ceil() as i32;
    let seen = |c: crate::path::Cell| crate::cast::seen(w, c);
    let floor = |c: crate::path::Cell| {
        seen(c).is_none_or(|k| {
            data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
        })
    };
    let lava = |c: crate::path::Cell| seen(c) == Some(data::BlockKind::Lava);
    (-r..=r)
        .flat_map(|dx| (-r..=r).map(move |dz| (dx, dz)))
        .filter(|(dx, dz)| f64::from(dx * dx + dz * dz).sqrt() <= rules.knock_reach)
        .any(|(dx, dz)| {
            let (x, z) = (fx + dx, fz + dz);
            let depth = 1 + rules.safe_drop;
            (fy - depth..=fy + 1).any(|y| lava((x, y, z)))
                || !(1..=depth).any(|down| floor((x, fy - down, z)))
        })
}

/// The blow now when the swing is charged, else a wait: with the target in reach a plain blow
/// for `why`.
pub fn plain_now(
    body: &Body,
    target: &Target,
    weapon: &Weapon,
    guard: &Guard,
    why: Plain,
) -> Strike {
    if weapon.due > 0 {
        Strike::Wait(Hold::Charging)
    } else if target.reach_from(eye(body)) <= guard.reach {
        Strike::Hit(Blow::Plain(why))
    } else {
        Strike::Wait(Hold::OutOfReach)
    }
}

/// One tick of a fight: jump now, strike now (critical or plain, with the reason), or wait.
pub fn when(
    w: &World,
    body: &Body,
    target: &Target,
    weapon: &Weapon,
    guard: &Guard,
    rules: &CritRules,
) -> Strike {
    if let Some(why) = refused(w, body, target, guard, rules) {
        return plain_now(body, target, weapon, guard, why);
    }
    // Falling now, in reach, charged: the server sees this body.
    if weapon.due == 0 && falls_in_reach(w, body, target, guard, rules) {
        return Strike::Hit(Blow::Crit);
    }
    if body.on_ground {
        let path = arc(w, body, true, rules);
        if let Some(why) = jump_refused(w, body, &path, guard, rules) {
            return plain_now(body, target, weapon, guard, why);
        }
        // The foe's next blow must not land while the body is in the air: the arc's ticks up to
        // the landing (its last tick, if it never lands within `arc_ticks`).
        let aloft = path
            .iter()
            .position(|b| b.on_ground)
            .map_or(path.len() as u64, |i| i as u64 + 1);
        match guard.foe_next {
            FoeNext::NotMelee => {}
            FoeNext::Due(d) if d > aloft => {}
            FoeNext::Unknown | FoeNext::Due(_) => {
                return plain_now(body, target, weapon, guard, Plain::FoeDue);
            }
        }
        // The first tick of the arc that falls in reach: the jump goes when the swing is charged
        // by then (`CRIT_LEAD`'s 7 ticks in the shooter's fight before), so the blow loses
        // nothing to the wait.
        let first = path
            .iter()
            .position(|b| falls_in_reach(w, b, target, guard, rules))
            .map(|i| i as u64 + 1);
        // A jump whose rise would carry the target out of reach is not taken: from the edge of
        // reach its ticks in the air let a melee foe close and strike first, and that blow knocks
        // an airborne body back whole (trace probe 46209849017, CI 46208353755: jumps from 2.99,
        // 2.72 and 2.82 off a wither skeleton, each hit in the air and knocked out to 4.2, two
        // swings in the fight, dead). Close in, a plain blow first.
        let leaves = |k: u64| {
            path.iter()
                .take(k as usize)
                .any(|b| target.reach_from(eye(b)) > guard.reach)
        };
        return match first {
            Some(k) if leaves(k) => plain_now(body, target, weapon, guard, Plain::LeavesReach),
            Some(k) if weapon.due <= k => Strike::Jump,
            Some(_) => Strike::Wait(Hold::Charging),
            None => plain_now(body, target, weapon, guard, Plain::NoFall),
        };
    }
    // In the air and not falling in reach now (or not charged): wait for the fall if it comes in
    // reach, charged, within `wait_ticks`.
    let path = arc(w, body, false, rules);
    let coming = path.iter().enumerate().any(|(i, b)| {
        let k = i as u64 + 1;
        k >= weapon.due
            && k <= weapon.due + rules.wait_ticks
            && falls_in_reach(w, b, target, guard, rules)
    });
    match (weapon.due, coming) {
        (_, true) => Strike::Wait(Hold::Falling),
        (0, false) => plain_now(body, target, weapon, guard, Plain::NoFall),
        (_, false) => Strike::Wait(Hold::Charging),
    }
}
