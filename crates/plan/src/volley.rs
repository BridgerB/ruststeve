//! The bow against mobs (issue 76, docs/problems/bow-mobs.md): a shot at a ranged mob the melee
//! loop cannot reach, modelled on the crystal shot (`bow::Plan::bow_step`): the bow to hand,
//! standing still on the ground, `use_item`, the draw held `bow::DRAW_HOLD` ticks, the release
//! once the look the server last heard is the aim, then the flight. The aim is taken again every
//! tick of the draw at the mob led by its seen velocity (`aim_at`).
//!
//! **A hit is the mob's hurt event from the bot** (`world::Entity::hurts`: `by_bot` with an arrow
//! damage type, at or after the release's server tick), never a disappearance: a mob that leaves
//! the entities after a shot is counted out of sight, not hit.
//!
//! **When**: inside a defend (`Task::Defend`), the planner asks `VolleyState::step` before the
//! defend's own step. It takes the tick when nothing bars a draw (`bar`) and the foe is one the
//! melee loop cannot reach (`melee_cannot_reach`): a shooter whose feet are over a strike's reach
//! above the eye, a blaze in flight, a shooter with no safe step toward it, or a foe the defend was
//! begun on for the bow (`shot_foe`: wall 30's leave-alone and `foe_except`'s over-the-reach
//! filter, both turned into a shot).
//!
//! **Never**: a draw under danger health, with a creeper within `flee_radius`, while a melee foe
//! presses the bot (`defend::pressing`), in a retreat, at a kind arrows are not shot at (an
//! enderman, a ghast, a creeper, the dragon), or with a bow that would break on the release.
//!
//! **Arrows**: the bot's own arrows stuck where it sees them and arrows or bows dropped (a
//! skeleton's loot), picked up after the fight on a found route, with no foe near.
//!
//! Every shot, hit, miss, kill, foe given up, draw let go and pickup writes a ledger note
//! (`notes`, taken by the planner each tick).

use data::{EntityKind, ItemKind};
use physics::Controls;
use world::{Act, Entity, World};

use crate::bow::{self, Aim, Miss, Stage};
use crate::defend::{self, Defend, DefendStatus};
use crate::hold::{self, Hold};
use crate::make::SurvivalRules;
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, TaskStatus, Walk};

/// Ticks a draw waits for the look the server heard to be the aim before it lets go anyway (the
/// crystal shot's figure, `bow::LOOK_WAIT`).
const LOOK_WAIT: u64 = 60;
/// The look the server heard is the aim within this, degrees (the crystal shot's `LOOK_NEAR`;
/// a mob's box is 0.6 wide, the crystal's 2: at 24 blocks a quarter degree is 0.10).
const LOOK_NEAR: f64 = 0.25;
/// The flight is waited for this many ticks past its predicted hit (the crystal shot's figure).
const FLIGHT_SPARE: u64 = 20;
/// Standing still: the horizontal speed under this a tick (the crystal shot's `STILL`).
const STILL: f64 = 0.003;
/// Ticks of the draw the aim may be lost (the mob behind a pillar a moment) before the draw is
/// let go: half a second.
const AIM_LOST_TICKS: u32 = 10;
/// Ticks a defend begun for the bow stands with no shot before it gives the foe up: a second,
/// the shooter fight's `defend::NO_WAY_TICKS`.
const NO_AIM_TICKS: u32 = defend::NO_WAY_TICKS;
/// Client ticks after a release in which an arrow that appears near the eye is taken as ours.
const OURS_TICKS: u64 = 3;
/// An arrow within this of the eye when it appears is ours (it starts 0.1 under the eye and
/// moves 3 blocks its first tick).
const OURS_NEAR: f64 = 4.0;
/// Client ticks an arrow of ours stays put before it counts as stuck: a second (the jar lets
/// one be collected 7 ticks after it lands, probe 46171938966).
const STUCK_TICKS: u64 = 20;
/// An arrow in the ground is gone after 1,200 ticks (the jar, probe 46171938966:
/// `AbstractArrow.tickDespawn`); one lying longer than this is not walked to, the walk's own
/// time kept in hand.
const ARROW_GONE_TICKS: u64 = 1200 - PICKUP_TICKS;
/// Moved less than this between two looks: put.
const STUCK_MOVE: f64 = 0.01;
/// Arrows of ours remembered at once.
const OURS_KEPT: usize = 64;
/// Ticks a pickup walk may take before it is let go (ten seconds: 12 blocks at a walk is 3).
const PICKUP_TICKS: u64 = 200;
/// A pickup cell refused for this many ticks after a walk to it ended (`FAILURE_MEMORY_TICKS`).
const PICKUP_REFUSE: u64 = crate::FAILURE_MEMORY_TICKS;

/// A target's box: half its width and its height over its feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub half: f64,
    pub height: f64,
}

// The stand-ins for 76-flight's `bow::body_of`, `bow::aim_moving` and `Entity::seen_vel`: each
// behind one function, so the swap is one line each.

/// The box of a kind shot at (vanilla `EntityType`: skeleton, stray and bogged 0.6 by 1.99, a
/// blaze 0.6 by 1.8, a wither skeleton 0.7 by 2.4). `None` for a kind never shot.
pub fn size_of(kind: EntityKind) -> Option<Size> {
    // A table, not a match: the kinds are a generated set of hundreds (no `_ =>` arm).
    const SIZES: &[(EntityKind, Size)] = &[
        (
            EntityKind::Skeleton,
            Size {
                half: 0.3,
                height: 1.99,
            },
        ),
        (
            EntityKind::Stray,
            Size {
                half: 0.3,
                height: 1.99,
            },
        ),
        (
            EntityKind::Bogged,
            Size {
                half: 0.3,
                height: 1.99,
            },
        ),
        (
            EntityKind::Blaze,
            Size {
                half: 0.3,
                height: 1.8,
            },
        ),
        (
            EntityKind::WitherSkeleton,
            Size {
                half: 0.35,
                height: 2.4,
            },
        ),
    ];
    SIZES.iter().find(|(k, _)| *k == kind).map(|(_, s)| *s)
}

/// A mob's velocity as seen, blocks a server tick. Until `world::Entity::seen_vel` lands, still.
pub fn seen_vel(_e: &Entity) -> [f64; 3] {
    [0.0; 3]
}

/// The margin the jar grows a box by for an arrow `age` ticks old (`ProjectileUtil.computeMargin`,
/// as `bow::margin_at`).
fn margin_at(age: usize) -> f64 {
    let a = f64::from(u32::try_from(age).unwrap_or(u32::MAX));
    ((a - 2.0) / 20.0).clamp(0.0, bow::MARGIN)
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The aim at a target with feet at `pos` moving at `vel`, from feet at `feet`: its middle led by
/// the velocity over the flight's ticks (a fixed point, five rounds), the low arc's pitch, then the
/// whole flight checked against its box (at its place at each tick, grown by the margin for the
/// tick's age) and the cells `blocked` says no arrow passes. The stand-in for `bow::aim_moving`.
pub fn aim_moving(
    feet: [f64; 3],
    pos: [f64; 3],
    vel: [f64; 3],
    size: Size,
    min_range: f64,
    max_range: f64,
    blocked: &mut impl FnMut(Cell) -> bool,
) -> Result<Aim, Miss> {
    let from = bow::start(feet);
    let range = dist(feet, pos);
    if range < min_range {
        return Err(Miss::Near);
    }
    if range > max_range {
        return Err(Miss::Far);
    }
    let at = |t: f64| {
        [
            pos[0] + vel[0] * t,
            pos[1] + vel[1] * t,
            pos[2] + vel[2] * t,
        ]
    };
    let mut ticks = 0.0f64;
    let mut pitch = 0.0f64;
    let mut mid = [pos[0], pos[1] + size.height / 2.0, pos[2]];
    for _ in 0..5 {
        let p = at(ticks);
        mid = [p[0], p[1] + size.height / 2.0, p[2]];
        let flat = (mid[0] - from[0]).hypot(mid[2] - from[2]);
        pitch = bow::solve_pitch(flat, mid[1] - from[1]).ok_or(Miss::NoArc)?;
        // The flight's ticks to that point across, at that pitch.
        let next = ticks_to(flat, pitch).ok_or(Miss::NoArc)?;
        if (next - ticks).abs() < 0.5 {
            break;
        }
        ticks = next;
    }
    let yaw = bow::yaw_toward(from, mid);
    #[allow(clippy::cast_possible_truncation)]
    let sent = pitch as f32;
    let d = bow::direction(yaw, f64::from(sent));
    let v = [d[0] * bow::SPEED, d[1] * bow::SPEED, d[2] * bow::SPEED];
    let points = bow::fly(from, v, bow::FLIGHT_TICKS);
    let flat = (mid[0] - from[0]).hypot(mid[2] - from[2]);
    for (i, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let m = margin_at(i);
        #[allow(clippy::cast_precision_loss)]
        let p = at(i as f64 + 1.0);
        let h = size.half + m;
        let lo = [p[0] - h, p[1] - m, p[2] - h];
        let hi = [p[0] + h, p[1] + size.height + m, p[2] + h];
        let hit = bow::segment_box(a, b, lo, hi);
        let end = hit.unwrap_or(1.0);
        let len = dist(a, b);
        let samples = (len / 0.1).ceil().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = samples as u32;
        for s in 0..n {
            let t = f64::from(s) / samples;
            if t >= end {
                break;
            }
            let q = [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ];
            let c = path::feet_cell(q);
            if blocked(c) {
                return Err(Miss::Blocked(c));
            }
        }
        if hit.is_some() {
            return Ok(Aim {
                yaw,
                pitch: sent,
                ticks: u32::try_from(i + 1).unwrap_or(u32::MAX),
                range,
                high: false,
            });
        }
        if (b[0] - from[0]).hypot(b[2] - from[2]) > flat + 2.0 * (size.half + bow::MARGIN) + 1.0 {
            break;
        }
    }
    Err(Miss::Wide)
}

/// Ticks of flight to `flat` across at `pitch`, fractional.
fn ticks_to(flat: f64, pitch: f64) -> Option<f64> {
    let p = pitch.to_radians();
    let (mut h, mut vh) = (0.0f64, bow::SPEED * p.cos());
    for i in 0..bow::FLIGHT_TICKS {
        if h + vh >= flat {
            #[allow(clippy::cast_precision_loss)]
            return Some(i as f64 + if vh > 0.0 { (flat - h) / vh } else { 0.0 });
        }
        h += vh;
        vh *= bow::DRAG;
    }
    None
}

/// Whether an arrow cannot pass a cell, strictly from what was seen: a cell never seen exposed is
/// rock (no X-ray), and a seen cell with any collision box, or water, stops it. Lava does not.
pub fn blocks_flight(w: &World, c: Cell) -> bool {
    crate::cast::seen(w, c).is_none_or(|k| {
        k == data::BlockKind::Water
            || data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
    })
}

/// The cells an enderman's box (0.6 by 2.9, `defend::ENDERMAN_HALF_WIDTH`, `ENDERMAN_HEIGHT`)
/// overlaps: an arrow on its way through one makes it teleport and is wasted (the jar,
/// probe 46171938966: `EnderMan.hurtServer` teleports on any `#is_projectile` source and takes
/// no damage), so a shot's flight counts them as blocks (bow-mobs wall 2).
pub fn enderman_cells(w: &World) -> Vec<Cell> {
    let mut out = Vec::new();
    for e in w.entities.values() {
        if e.dead || e.kind != EntityKind::Enderman {
            continue;
        }
        let h = defend::ENDERMAN_HALF_WIDTH;
        let lo = path::feet_cell([e.pos[0] - h, e.pos[1], e.pos[2] - h]);
        let hi = path::feet_cell([
            e.pos[0] + h,
            e.pos[1] + defend::ENDERMAN_HEIGHT,
            e.pos[2] + h,
        ]);
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                for z in lo.2..=hi.2 {
                    out.push((x, y, z));
                }
            }
        }
    }
    out
}

/// The aim from feet at `feet` at the mob `e`, within `max_range`: through cells seen open,
/// never through an enderman.
pub fn aim_at(w: &World, feet: [f64; 3], e: &Entity, max_range: f64) -> Result<Aim, Miss> {
    let size = size_of(e.kind).ok_or(Miss::NoArc)?;
    let endermen = enderman_cells(w);
    let mut blocked = |c: Cell| endermen.contains(&c) || blocks_flight(w, c);
    aim_moving(
        feet,
        e.pos,
        seen_vel(e),
        size,
        defend::STRIKE_REACH,
        max_range,
        &mut blocked,
    )
}

/// Kinds an arrow is never drawn on: a creeper is never fought; an enderman is never hurt by an
/// arrow (the jar, probe 46171938966: `EnderMan.hurtServer` teleports on any `#is_projectile`
/// source and takes 0 damage; bow-mobs wall 2) and is the pocket's (`Plan::ender_threat`); a
/// ghast and the dragon wait for the jar's facts (docs/problems/bow-mobs.md).
pub fn never_shot(kind: EntityKind, rules: &SurvivalRules) -> bool {
    rules.never_fight.contains(&kind)
        || matches!(
            kind,
            EntityKind::Enderman | EntityKind::Ghast | EntityKind::EnderDragon
        )
        || size_of(kind).is_none()
}

/// What bars a draw now. A closed set: each is named in the draw's ledger note.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Bar {
    /// `bow_shoot` is off in the rules.
    Off,
    /// A kind never shot at.
    Kind(EntityKind),
    NoBow,
    NoArrows,
    /// The best bow held has this many uses left: it would break on the release.
    Worn(i32),
    /// Health at or under the danger line.
    Danger,
    /// Health at or under the shooter retreat line: no new shot begun.
    Hurt,
    /// A creeper (a never-fight kind) within `flee_radius`, at this distance.
    Creeper(i32, f64),
    /// A melee foe presses the bot.
    Pressed(i32, EntityKind),
    /// The defend is a retreat.
    Retreat,
    /// Seven rods held: no blaze is gone after.
    Rods,
    /// Left alone after `volley_misses` misses.
    Refused,
}

/// The most uses left on a bow held, if any is held.
pub fn bow_uses(w: &World) -> Option<i32> {
    w.inventory
        .slots
        .iter()
        .filter(|(_, (k, _))| *k == ItemKind::Bow)
        .map(|(s, _)| {
            w.inventory
                .uses_left(*s)
                .unwrap_or_else(|| data::generated::item_props::max_damage(ItemKind::Bow))
        })
        .max()
}

/// The nearest live never-fight kind within `flee_radius` of the feet.
pub fn creeper_near(w: &World, rules: &SurvivalRules) -> Option<(i32, f64)> {
    let body = w.body?;
    defend::creeper_within(w, rules, body.pos).map(|(id, _, d)| (id, d))
}

/// What bars a draw on a `kind` foe `foe` now, in order; `None` when nothing does. `start`: a new
/// shot, which also wants health over the shooter retreat line.
pub fn bar(
    w: &World,
    rules: &SurvivalRules,
    foe: i32,
    kind: EntityKind,
    refused: bool,
    start: bool,
) -> Option<Bar> {
    if !rules.bow_shoot {
        return Some(Bar::Off);
    }
    if never_shot(kind, rules) {
        return Some(Bar::Kind(kind));
    }
    let Some(uses) = bow_uses(w) else {
        return Some(Bar::NoBow);
    };
    if uses < rules.bow_min_uses {
        return Some(Bar::Worn(uses));
    }
    if bow::arrows(w) < 1 {
        return Some(Bar::NoArrows);
    }
    if defend::in_danger(w, rules) {
        return Some(Bar::Danger);
    }
    if start
        && w.player
            .health
            .is_some_and(|h| h <= defend::retreat_line(w, rules))
    {
        return Some(Bar::Hurt);
    }
    if let Some((id, d)) = creeper_near(w, rules) {
        return Some(Bar::Creeper(id, d));
    }
    if let Some((id, k)) = defend::pressing(w, rules, foe) {
        return Some(Bar::Pressed(id, k));
    }
    if kind == EntityKind::Blaze && crate::craft::count(w, ItemKind::BlazeRod) >= crate::RODS_WANTED
    {
        return Some(Bar::Rods);
    }
    if refused {
        return Some(Bar::Refused);
    }
    None
}

/// Whether a blaze hangs in the air: the cell under its feet seen and empty.
pub fn in_flight(w: &World, e: &Entity) -> bool {
    let c = path::feet_cell(e.pos);
    let under = (c.0, c.1 - 1, c.2);
    e.kind == EntityKind::Blaze
        && crate::cast::seen(w, under).is_some_and(|k| {
            data::generated::shapes::collision(k) == Some(data::types::Collision::Empty)
        })
}

/// Whether the melee loop cannot reach this foe: its feet over a strike's reach above the eye, a
/// blaze in flight, or a shooter's fight with no safe step toward it (`Defend::no_way`), or a
/// defend begun for the bow. A foe within a strike is never shot (`aim_moving`'s least range).
pub fn melee_cannot_reach(w: &World, d: &Defend, e: &Entity) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let eye_y = body.pos[1] + physics::EYE_HEIGHT;
    d.by_bow || d.no_way > 0 || e.pos[1] - eye_y > defend::STRIKE_REACH || in_flight(w, e)
}

/// The shot in hand.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Volley {
    pub target: i32,
    pub kind: EntityKind,
    pub aim: Aim,
    pub stage: Stage,
    pub begun: u64,
    /// Ticks of this draw with no aim (the last one held).
    pub lost: u32,
}

/// An arrow loosed, waited for.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub target: i32,
    pub kind: EntityKind,
    pub released: u64,
    pub released_server: u64,
    pub ticks: u32,
    pub range: f64,
}

/// One foe's account.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Foe {
    pub id: i32,
    pub shots: u32,
    pub hits: u32,
    pub misses: u32,
    /// The newest hurt (server tick) a flight claimed: one hurt is one hit.
    pub claimed: u64,
    pub killed: bool,
}

/// An arrow of ours: its id, where it was last, and since when (our tick).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ours {
    pub id: i32,
    pub at: [f64; 3],
    pub since: u64,
}

/// A walk to pick something up.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pickup {
    pub walk: Walk,
    pub what: String,
    pub begun: u64,
    pub arrows_before: i32,
    pub bows_before: i32,
}

/// The volley's state, one field of `Plan` (`Plan::volley`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct VolleyState {
    pub doing: Option<Volley>,
    pub flights: Vec<Flight>,
    /// The last tick `step` drove the shot (a gap means another row took the controls).
    pub driven_at: u64,
    /// The yaw and pitch sent last tick (the look the server hears next).
    pub sent: Option<(f64, f32)>,
    pub shots: u32,
    pub hits: u32,
    pub misses: u32,
    /// Shots whose mob left the entities with no hurt heard: neither hit nor miss.
    pub unseen: u32,
    pub kills: u32,
    /// Arrows shot at foes that died after an arrow hit them: arrows per kill is this over `kills`.
    pub kill_arrows: u32,
    /// Kills and the arrows shot at those foes, by kind (arrows per blaze kill is the issue's
    /// measure).
    pub by_kind: Vec<(EntityKind, u32, u32)>,
    pub per: Vec<Foe>,
    /// Foes left alone, until a tick.
    pub refused: Vec<(i32, u64)>,
    /// Ticks the defend begun for the bow had no shot.
    pub no_aim: u32,
    pub ours: Vec<Ours>,
    pub pickup: Option<Pickup>,
    pub pickups: u32,
    pub arrows_picked: u32,
    /// Cells walked to for a pickup, refused until a tick.
    pub picked_cells: Vec<(Cell, u64)>,
    /// Draws let go before the release.
    pub let_go: u32,
    /// Ticks the bow was worn to `bow_min_uses` when a shot was wanted, noted once a fight.
    pub worn_noted: bool,
    /// Foes an arrow hurt this tick (the planner marks the defend's last blow).
    #[serde(skip)]
    pub hit_now: Vec<i32>,
    /// Ledger notes (what, why) for the planner to write.
    #[serde(skip)]
    pub notes: Vec<(String, String)>,
    /// Acts to send beside the tick's own (a release when a draw is let go).
    #[serde(skip)]
    pub acts: Vec<Act>,
}

fn foe_mut(per: &mut Vec<Foe>, id: i32) -> &mut Foe {
    if let Some(i) = per.iter().position(|f| f.id == id) {
        return &mut per[i];
    }
    per.push(Foe {
        id,
        ..Foe::default()
    });
    if per.len() > 64 {
        per.remove(0);
    }
    let last = per.len() - 1;
    &mut per[last]
}

/// A hurt by the bot's arrow on `e` at or after `since` (server ticks) and after `claimed`.
fn arrow_hurt(e: &Entity, since: u64, claimed: u64) -> Option<u64> {
    e.hurts
        .iter()
        .filter(|h| h.by_bot && h.damage_type.ends_with("arrow"))
        .map(|h| h.at_tick)
        .find(|t| *t >= since && (claimed == 0 || *t > claimed))
}

impl VolleyState {
    fn note(&mut self, what: String, why: String) {
        self.notes.push((what, why));
    }

    /// Whether `id` is left alone now.
    pub fn refused(&self, id: i32, tick: u64) -> bool {
        self.refused
            .iter()
            .any(|(f, until)| *f == id && tick < *until)
    }

    /// Arrows per kill, as a ratio; `None` before a kill.
    pub fn arrows_per_kill(&self) -> Option<f64> {
        (self.kills > 0).then(|| f64::from(self.kill_arrows) / f64::from(self.kills))
    }

    /// Every tick, whatever runs: the flights judged (a hit by the mob's hurt from the bot's
    /// arrow, a miss past the flight's time, out of sight when the mob left with nothing heard),
    /// kills read, and our new arrows remembered.
    pub fn watch(&mut self, w: &World, rules: &SurvivalRules, tick: u64) {
        self.hit_now.clear();
        let flights = std::mem::take(&mut self.flights);
        for f in flights {
            let e = w.entities.get(&f.target);
            let claimed = self
                .per
                .iter()
                .find(|x| x.id == f.target)
                .map_or(0, |x| x.claimed);
            if let Some(at) = e.and_then(|e| arrow_hurt(e, f.released_server, claimed)) {
                self.hits += 1;
                let rec = foe_mut(&mut self.per, f.target);
                rec.hits += 1;
                rec.claimed = at;
                let (fh, fs) = (rec.hits, rec.shots);
                self.hit_now.push(f.target);
                let health = e.and_then(Entity::health);
                self.note(
                    format!("volley: hit {:?} {}", f.kind, f.target),
                    format!(
                        "{} ticks after the release, {:.1} off; its health {health:?}; {fh} hits of {fs} shots on it; {} hits of {} shots",
                        tick.saturating_sub(f.released),
                        f.range,
                        self.hits,
                        self.shots
                    ),
                );
                continue;
            }
            if e.is_none() {
                self.unseen += 1;
                self.note(
                    format!("volley: {:?} {} out of sight after the shot", f.kind, f.target),
                    format!(
                        "no hurt heard before it left the entities, {} ticks after the release: not counted",
                        tick.saturating_sub(f.released)
                    ),
                );
                continue;
            }
            if tick.saturating_sub(f.released) > u64::from(f.ticks) + FLIGHT_SPARE {
                self.misses += 1;
                let rec = foe_mut(&mut self.per, f.target);
                rec.misses += 1;
                let n = rec.misses;
                self.note(
                    format!("volley: shot at {:?} {} missed", f.kind, f.target),
                    format!(
                        "no hurt {} ticks after the release ({} predicted), {:.1} off; {n} misses on it",
                        tick.saturating_sub(f.released),
                        f.ticks,
                        f.range
                    ),
                );
                if n >= rules.volley_misses && !self.refused(f.target, tick) {
                    self.refused.retain(|(_, until)| tick < *until);
                    self.refused
                        .push((f.target, tick + crate::FAILURE_MEMORY_TICKS));
                    self.note(
                        format!("volley: {:?} {} left alone", f.kind, f.target),
                        format!(
                            "{n} misses (volley_misses {}); for {} ticks",
                            rules.volley_misses,
                            crate::FAILURE_MEMORY_TICKS
                        ),
                    );
                }
                continue;
            }
            self.flights.push(f);
        }
        // Kills: a foe an arrow hit that died.
        let dead: Vec<(i32, u32, EntityKind)> = self
            .per
            .iter()
            .filter(|f| !f.killed && f.hits > 0)
            .filter_map(|f| {
                let e = w.entities.get(&f.id)?;
                (e.dead || e.health().is_some_and(|h| h <= 0.0)).then_some((f.id, f.shots, e.kind))
            })
            .collect();
        for (id, shots, kind) in dead {
            foe_mut(&mut self.per, id).killed = true;
            self.kills += 1;
            self.kill_arrows += shots;
            match self.by_kind.iter_mut().find(|k| k.0 == kind) {
                Some(k) => {
                    k.1 += 1;
                    k.2 += shots;
                }
                None => self.by_kind.push((kind, 1, shots)),
            }
            self.note(
                format!("volley: kill {kind:?} {id}"),
                format!(
                    "{shots} arrows on it; {} kills, {:.2} arrows a kill; {} arrows left",
                    self.kills,
                    self.arrows_per_kill().unwrap_or(0.0),
                    bow::arrows(w)
                ),
            );
        }
        self.remember_ours(w, tick);
    }

    /// Arrows that appear by the eye just after a release are ours; each is followed until it
    /// lies still (stuck) or leaves.
    fn remember_ours(&mut self, w: &World, tick: u64) {
        self.ours
            .retain(|o| w.entities.get(&o.id).is_some_and(|e| !e.dead));
        for o in &mut self.ours {
            if let Some(e) = w.entities.get(&o.id)
                && dist(e.pos, o.at) > STUCK_MOVE
            {
                o.at = e.pos;
                o.since = tick;
            }
        }
        let Some(body) = w.body else {
            return;
        };
        let fresh = self
            .flights
            .iter()
            .any(|f| tick.saturating_sub(f.released) <= OURS_TICKS);
        if !fresh {
            return;
        }
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let released = self
            .flights
            .iter()
            .map(|f| f.released_server)
            .max()
            .unwrap_or(0);
        let new: Vec<Ours> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                e.kind == EntityKind::Arrow
                    && !e.dead
                    && e.first_seen >= released
                    && dist(e.pos, eye) <= OURS_NEAR
                    && !self.ours.iter().any(|o| o.id == **id)
            })
            .map(|(id, e)| Ours {
                id: *id,
                at: e.pos,
                since: tick,
            })
            .collect();
        self.ours.extend(new);
        let over = self.ours.len().saturating_sub(OURS_KEPT);
        self.ours.drain(..over);
    }

    /// A draw left under way when the defend is no longer the task (an escape cut it, the row
    /// ended): let go, or the bow stays drawn and the body slowed through whatever runs next.
    pub fn let_go_outside(&mut self, task: &str) {
        if self.doing.is_some() {
            self.let_go(format!("the defend is over; {task} runs"));
            self.doing = None;
        }
    }

    /// Lets a draw go, noted, if one is under way.
    fn let_go(&mut self, why: String) {
        if let Some(v) = self.doing.take()
            && matches!(v.stage, Stage::Draw { .. })
        {
            self.acts.push(Act::ReleaseUse);
            self.let_go += 1;
            self.note(
                format!("volley: draw on {:?} {} let go", v.kind, v.target),
                format!("{why}; {} draws let go", self.let_go),
            );
        }
    }

    /// One tick of the volley inside a defend, before the defend's own step. `Some` when the
    /// volley takes the tick (the controls, an act, and the defend's status), `None` when the
    /// defend steps as it would.
    pub fn step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        d: &mut Defend,
        tick: u64,
    ) -> Option<(Controls, Option<Act>, DefendStatus)> {
        let gap = tick.saturating_sub(self.driven_at) > 1;
        self.driven_at = tick;
        if gap && self.doing.is_some() {
            self.let_go("another row had the controls (a gap)".to_owned());
        }
        if self.doing.as_ref().is_some_and(|v| v.target != d.foe) {
            self.let_go(format!("the defend turned to {:?} {}", d.kind, d.foe));
        }
        let body = w.body?;
        let Some(e) = w.entities.get(&d.foe).filter(|e| !e.dead) else {
            self.let_go("the foe is gone".to_owned());
            return None;
        };
        // The fight's own bound while the volley drives it (`Defend::step`'s FIGHT_TICKS does
        // not run): three times the misses' allowance of shots on one foe, then it is left.
        let on = self
            .per
            .iter()
            .find(|f| f.id == d.foe)
            .map_or(0, |f| f.shots);
        if on >= rules.volley_misses.saturating_mul(3) && !self.refused(d.foe, tick) {
            self.refused.retain(|(_, until)| tick < *until);
            self.refused
                .push((d.foe, tick + crate::FAILURE_MEMORY_TICKS));
            self.note(
                format!("volley: {:?} {} left alone", d.kind, d.foe),
                format!(
                    "{on} shots on it, no kill; for {} ticks",
                    crate::FAILURE_MEMORY_TICKS
                ),
            );
        }
        let refused = self.refused(d.foe, tick);
        let start = self.doing.is_none();
        if let Some(b) = bar(w, rules, d.foe, d.kind, refused, start)
            .or_else(|| (d.stance == defend::Stance::Retreat).then_some(Bar::Retreat))
        {
            if let Bar::Worn(uses) = b
                && !self.worn_noted
            {
                self.worn_noted = true;
                self.note(
                    "volley: the bow is worn".to_owned(),
                    format!(
                        "{uses} uses left, under bow_min_uses {}: no draw",
                        rules.bow_min_uses
                    ),
                );
            }
            self.let_go(format!("{b:?}"));
            return self.no_shot(d, tick, &format!("{b:?}"));
        }
        if !melee_cannot_reach(w, d, e) {
            self.let_go("the melee reaches it".to_owned());
            return None;
        }
        let aim = aim_at(w, body.pos, e, rules.volley_max_range);
        let mut v = match (self.doing.take(), aim) {
            (None, Ok(a)) => {
                self.no_aim = 0;
                self.note(
                    format!("volley: aim at {:?} {}", d.kind, d.foe),
                    format!(
                        "from {:?}, {:.1} off, {:.1} over the eye, pitch {:.1}, yaw {:.1}, {} ticks of flight; {} arrows, the bow {:?} uses",
                        path::feet_cell(body.pos),
                        a.range,
                        e.pos[1] - (body.pos[1] + physics::EYE_HEIGHT),
                        a.pitch,
                        a.yaw,
                        a.ticks,
                        bow::arrows(w),
                        bow_uses(w)
                    ),
                );
                Volley {
                    target: d.foe,
                    kind: d.kind,
                    aim: a,
                    stage: Stage::Hold,
                    begun: tick,
                    lost: 0,
                }
            }
            (None, Err(m)) => return self.no_shot(d, tick, &format!("{m:?}")),
            (Some(mut v), Ok(a)) => {
                v.aim = a;
                v.lost = 0;
                v
            }
            (Some(mut v), Err(m)) => {
                v.lost += 1;
                if v.lost > AIM_LOST_TICKS {
                    self.doing = Some(v);
                    self.let_go(format!("no aim for {AIM_LOST_TICKS} ticks: {m:?}"));
                    return self.no_shot(d, tick, &format!("{m:?}"));
                }
                v
            }
        };
        let look = Controls {
            yaw: v.aim.yaw,
            pitch: Some(v.aim.pitch),
            ..Controls::default()
        };
        let mut act = None;
        match v.stage {
            Stage::Hold => match hold::toward(w, ItemKind::Bow) {
                Hold::Held => v.stage = Stage::Settle,
                Hold::Act(a) => act = Some(a),
                Hold::Wait => {}
                Hold::Missing => {
                    self.note("volley: no bow in the inventory".to_owned(), String::new());
                    return None;
                }
            },
            Stage::Settle => {
                let speed = body.vel[0].hypot(body.vel[2]);
                if body.on_ground && speed < STILL {
                    act = Some(Act::UseItem);
                    v.stage = Stage::Draw { since: tick };
                }
            }
            Stage::Draw { since } => {
                let held = tick.saturating_sub(since);
                // The look heard is the one sent last tick: matched against it, since a moving
                // target's aim moves each tick.
                let (yaw, pitch) = self.sent.unwrap_or((v.aim.yaw, v.aim.pitch));
                let heard = bow::yaw_gap(f64::from(w.player.yaw), yaw) <= LOOK_NEAR
                    && (f64::from(w.player.pitch) - f64::from(pitch)).abs() <= LOOK_NEAR;
                if held >= bow::DRAW_HOLD && (heard || held >= bow::DRAW_HOLD + LOOK_WAIT) {
                    act = Some(Act::ReleaseUse);
                    self.shots += 1;
                    let rec = foe_mut(&mut self.per, v.target);
                    rec.shots += 1;
                    let on = rec.shots;
                    self.note(
                        format!("volley: shot at {:?} {}", v.kind, v.target),
                        format!(
                            "from {:?}, {:.1} off, drawn {held} ticks, pitch {:.2} (heard {:.2}), yaw {:.2} (heard {:.2}){}; shot {on} on it, {} in all; {} arrows left",
                            path::feet_cell(body.pos),
                            v.aim.range,
                            v.aim.pitch,
                            w.player.pitch,
                            v.aim.yaw,
                            w.player.yaw,
                            if heard { "" } else { ", the look never matched" },
                            self.shots,
                            bow::arrows(w).saturating_sub(1)
                        ),
                    );
                    self.flights.push(Flight {
                        target: v.target,
                        kind: v.kind,
                        released: tick,
                        released_server: w.session.server_ticks,
                        ticks: v.aim.ticks,
                        range: v.aim.range,
                    });
                    // The next draw begins from the bow in hand.
                    self.sent = Some((v.aim.yaw, v.aim.pitch));
                    // A shot that lands is a blow: the defend's patience starts again.
                    return Some((look, act, DefendStatus::Running));
                }
            }
            Stage::Flight { .. } => v.stage = Stage::Settle,
        }
        self.sent = Some((v.aim.yaw, v.aim.pitch));
        self.doing = Some(v);
        Some((look, act, DefendStatus::Running))
    }

    /// No shot this tick: a defend begun for the bow stands facing its foe a second, then gives
    /// it up (left alone a while, noted); any other defend steps as it would.
    fn no_shot(
        &mut self,
        d: &mut Defend,
        tick: u64,
        why: &str,
    ) -> Option<(Controls, Option<Act>, DefendStatus)> {
        if !d.by_bow {
            return None;
        }
        self.no_aim += 1;
        if self.no_aim < NO_AIM_TICKS {
            return Some((Controls::default(), None, DefendStatus::Running));
        }
        self.no_aim = 0;
        self.refused.retain(|(_, until)| tick < *until);
        self.refused
            .push((d.foe, tick + crate::FAILURE_MEMORY_TICKS));
        d.given_up = true;
        self.note(
            format!("volley: no shot at {:?} {}", d.kind, d.foe),
            format!("{NO_AIM_TICKS} ticks with none ({why}); left alone a while"),
        );
        Some((Controls::default(), None, DefendStatus::Done))
    }

    /// The things to pick up, nearest first: our arrows lying still `STUCK_TICKS` and dropped
    /// arrows and bows, each within `volley_pick_radius` and in plain sight of the eye (no
    /// X-ray), their cells not refused.
    pub fn pickable(
        &self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
    ) -> Vec<(f64, Cell, String)> {
        let Some(body) = w.body else {
            return Vec::new();
        };
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let ok = |p: [f64; 3]| {
            let c = path::feet_cell(p);
            dist(body.pos, p) <= rules.volley_pick_radius
                && defend::sight(w, eye, [p[0], p[1] + 0.1, p[2]])
                && !self
                    .picked_cells
                    .iter()
                    .any(|(x, until)| *x == c && tick < *until)
        };
        let mut out: Vec<(f64, Cell, String)> = Vec::new();
        for o in &self.ours {
            let lying = tick.saturating_sub(o.since);
            if (STUCK_TICKS..ARROW_GONE_TICKS).contains(&lying) && ok(o.at) {
                out.push((
                    dist(body.pos, o.at),
                    path::feet_cell(o.at),
                    format!("our arrow {} stuck", o.id),
                ));
            }
        }
        for (id, e) in &w.entities {
            if e.dead {
                continue;
            }
            if let Some((k @ (ItemKind::Arrow | ItemKind::Bow), n)) = e.item()
                && ok(e.pos)
            {
                out.push((
                    dist(body.pos, e.pos),
                    path::feet_cell(e.pos),
                    format!("{n} {} dropped ({id})", k.name().unwrap_or_default()),
                ));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }

    /// After a fight, with no foe near (`quiet`): a walk to the nearest thing to pick up on a
    /// found route, a tick at a time. `None` when there is nothing to pick up or no route.
    pub fn collect(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        quiet: bool,
        tick: u64,
    ) -> Option<Controls> {
        if !rules.bow_shoot {
            return None;
        }
        if !quiet {
            if let Some(p) = self.pickup.take() {
                self.picked_cells
                    .push((p.walk.target, tick + PICKUP_REFUSE));
                self.note(
                    format!("volley: pickup of {} cut", p.what),
                    "a foe near".to_owned(),
                );
            }
            return None;
        }
        if self.pickup.is_none() {
            self.picked_cells.retain(|(_, until)| tick < *until);
            for (_, c, what) in self.pickable(w, rules, tick).into_iter().take(3) {
                let mut walk = Walk::new(c, Goal::Near { pos: c, range: 1.0 }, Arrive::Goal, tick);
                self.picked_cells.push((c, tick + PICKUP_REFUSE));
                if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                    self.note(
                        format!("volley: pick up {what} at {c:?}"),
                        format!("no foe near; {} arrows held", bow::arrows(w)),
                    );
                    self.pickup = Some(Pickup {
                        walk,
                        what,
                        begun: tick,
                        arrows_before: bow::arrows(w),
                        bows_before: crate::craft::count(w, ItemKind::Bow),
                    });
                    break;
                }
            }
        }
        let p = self.pickup.as_mut()?;
        let (c, status) = p.walk.step(w, tick);
        let long = tick.saturating_sub(p.begun) > PICKUP_TICKS;
        if status == TaskStatus::Running && !long {
            return Some(c);
        }
        let p = self.pickup.take()?;
        let arrows = (bow::arrows(w) - p.arrows_before).max(0);
        let bows = (crate::craft::count(w, ItemKind::Bow) - p.bows_before).max(0);
        self.pickups += 1;
        self.arrows_picked += u32::try_from(arrows).unwrap_or(0);
        self.note(
            format!("volley: pickup of {} over", p.what),
            format!(
                "{status:?}{}; {arrows} arrows and {bows} bows gained, {} arrows held; {} pickups, {} arrows picked up",
                if long { ", too long" } else { "" },
                bow::arrows(w),
                self.pickups,
                self.arrows_picked
            ),
        );
        None
    }
}

/// The foe the defend row takes for the bow when `defend::foe_except` gives none: the nearest
/// live shooter within `volley_max_range` that the melee loop leaves (`soft`: wall 30's
/// leave-alone, a foe a fight never struck; or feet over a strike's reach above the eye; or a
/// blaze in flight), not in `hard` (ignored for any other reason), with a shot from where the bot
/// stands and nothing barring a new draw.
pub fn shot_foe(
    w: &World,
    rules: &SurvivalRules,
    state: &VolleyState,
    soft: &[i32],
    hard: &[i32],
    tick: u64,
) -> Option<(i32, EntityKind)> {
    let body = w.body?;
    let eye_y = body.pos[1] + physics::EYE_HEIGHT;
    let mut v: Vec<(f64, i32, EntityKind)> = w
        .entities
        .iter()
        .filter(|(id, e)| {
            !e.dead
                && rules.ranged.contains(&e.kind)
                && !hard.contains(id)
                && (soft.contains(id) || e.pos[1] - eye_y > defend::STRIKE_REACH || in_flight(w, e))
        })
        .map(|(id, e)| (dist(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= rules.volley_max_range)
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter()
        .filter(|(_, id, kind)| bar(w, rules, *id, *kind, state.refused(*id, tick), true).is_none())
        .find(|(_, id, _)| {
            w.entities
                .get(id)
                .is_some_and(|e| aim_at(w, body.pos, e, rules.volley_max_range).is_ok())
        })
        .map(|(_, id, k)| (id, k))
}
