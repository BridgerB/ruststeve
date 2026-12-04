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
//! filter, both turned into a shot), or a `shot_only` kind (a ghast: shot in sight within
//! `shot_only_max_range`, never a melee foe, never in `ranged`).
//!
//! **Fireballs first**: a fireball (a ghast's or a blaze's) whose line passes within its kind's
//! clearance of the body (`defend::clear_of`: a ghast's blast reach 2, a blaze's 1.5) bars a draw (`Bar::Fireball`): the draw is let go and, in a
//! defend begun for the bow, the volley steps out of the line itself (`VolleyState::dodge`); in
//! any other the defend's own dodge runs. An arrow is never aimed at a fireball (an arrow does not
//! return a ghast's: config/archery.toml).
//!
//! **Never**: a draw under danger health, with a creeper within `flee_radius`, while a melee foe
//! presses the bot (`defend::pressing`), with a fireball in line, in a retreat, at a kind arrows
//! are not shot at (an enderman, a creeper, the dragon), or with a bow that would break on the
//! release.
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

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Where to lead from, and on what: the mob's place pushed on by its seen velocity over the
/// sample's age and one tick more (the release goes out before that tick's look), and that
/// velocity (`Entity::seen_vel_now`, zero once it stood still, none before two moves or after a
/// teleport: then it is taken as still).
pub fn lead(w: &World, e: &Entity) -> ([f64; 3], [f64; 3]) {
    let Some(v) = e.seen_vel_now(w.ticks) else {
        return (e.pos, [0.0; 3]);
    };
    #[allow(clippy::cast_precision_loss)]
    let age = e.seen_vel_at.map_or(0, |at| w.ticks.saturating_sub(at)) as f64 + 1.0;
    (
        [
            e.pos[0] + v[0] * age,
            e.pos[1] + v[1] * age,
            e.pos[2] + v[2] * age,
        ],
        v,
    )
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

// >>> 76 (bow-mobs wall 23): armed-snapshot races of Dec 4 took 12 arrow hits "by player" on
// the volley's side against 4 with it off (47327528186, 47329101598 against 47308494611,
// 47318550770, 47318330021): a bot drew through another.
/// A player's box: the jar's `EntityType.PLAYER` sized 0.6 by 1.8.
pub const PLAYER_HALF_WIDTH: f64 = 0.3;
pub const PLAYER_HEIGHT: f64 = 1.8;

/// The cells another player's box overlaps (not the bot's own): an arrow is never drawn through
/// one.
pub fn player_cells(w: &World) -> Vec<Cell> {
    let me = w.player.entity_id;
    let mut out = Vec::new();
    for (id, e) in &w.entities {
        if e.dead || e.kind != EntityKind::Player || Some(*id) == me {
            continue;
        }
        let h = PLAYER_HALF_WIDTH;
        let lo = path::feet_cell([e.pos[0] - h, e.pos[1], e.pos[2] - h]);
        let hi = path::feet_cell([e.pos[0] + h, e.pos[1] + PLAYER_HEIGHT, e.pos[2] + h]);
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
// <<< 76

/// The aim from feet at `feet` at the mob `e`, within `max_range`: through cells seen open,
/// never through an enderman or another player.
pub fn aim_at(w: &World, feet: [f64; 3], e: &Entity, max_range: f64) -> Result<Aim, Miss> {
    let body = bow::body_of(e.kind).ok_or(Miss::NoArc)?;
    let endermen = enderman_cells(w);
    let players = player_cells(w);
    let mut blocked =
        |c: Cell| endermen.contains(&c) || players.contains(&c) || blocks_flight(w, c);
    let (pos, vel) = lead(w, e);
    bow::aim_moving(
        feet,
        pos,
        vel,
        body,
        defend::STRIKE_REACH,
        max_range,
        &mut blocked,
    )
}

/// Kinds an arrow is never drawn on: a creeper is never fought; an enderman is never hurt by an
/// arrow (the jar, probe 46171938966: `EnderMan.hurtServer` teleports on any `#is_projectile`
/// source and takes 0 damage; bow-mobs wall 2) and is the pocket's (`Plan::ender_threat`); a
/// ghast is shot directly, never its fireball: an arrow cannot return one (jar: deflection NONE,
/// `AbstractHurtingProjectile.hurtServer` false; bow-mobs wall 3); the dragon is the dragon
/// fight's. Only the `ranged` kinds and the `shot_only` kinds (a ghast: 10 health, 2 full-draw
/// arrows, config/archery.toml) are shot at all: a melee foe is the melee loop's.
///
/// If piglins are ever added to `ranged` (or `shot_only`), #82's rule must be added here too: a
/// calm piglin, never a brute, is not shot while the bot wears a #piglin_safe_armor piece.
pub fn never_shot(kind: EntityKind, rules: &SurvivalRules) -> bool {
    rules.never_fight.contains(&kind)
        || matches!(kind, EntityKind::Enderman | EntityKind::EnderDragon)
        || !(rules.ranged.contains(&kind) || rules.shot_only.contains(&kind))
        || bow::body_of(kind).is_none()
}

/// The farthest shot at a `kind`: `shot_only_max_range` for a `shot_only` kind (a ghast's box is
/// 4 wide), else `volley_max_range`.
pub fn max_range(kind: EntityKind, rules: &SurvivalRules) -> f64 {
    if rules.shot_only.contains(&kind) {
        rules.shot_only_max_range
    } else {
        rules.volley_max_range
    }
}

/// The body's middle, where a fireball is judged against (`defend`'s figure: 0.9 over the feet).
fn middle(p: [f64; 3]) -> [f64; 3] {
    [p[0], p[1] + 0.9, p[2]]
}

/// The nearest live fireball whose line passes within its kind's clearance of the body at `feet`
/// (`defend::fireball_in_line`, the finder defend's own dodge uses too: a ghast's within
/// `defend::LARGE_FIREBALL_CLEAR`, a blaze's within `defend::DODGE_CLEAR`): its id, its distance
/// and the side to step out to.
pub fn fireball_in_line(w: &World, feet: [f64; 3]) -> Option<(i32, f64, [f64; 2])> {
    defend::fireball_in_line(w, middle(feet), &[]).map(|b| (b.id, b.far, b.side))
}

/// The clearance of the fireball with this id (`defend::clear_of` its kind), for the notes.
fn clear_of_id(w: &World, id: i32) -> f64 {
    w.entities
        .get(&id)
        .map_or(defend::DODGE_CLEAR, |e| defend::clear_of(e.kind))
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
    /// A fireball (this id, this far) whose line passes within `defend::DODGE_CLEAR`: the dodge
    /// comes first.
    Fireball(i32, f64),
    /// The defend is a retreat.
    Retreat,
    /// Seven rods held: no blaze is gone after.
    Rods,
    /// Left alone after `volley_misses` misses.
    Refused,
    // >>> string (issue 76, 4d): the sight rule.
    /// The foe is not seen (`seen::entity_seen`) when a draw would begin.
    Unseen,
    // <<< string
}

/// The most uses left on a bow held, if any is held. A bow on the cursor counts (taken at full
/// uses: the cursor's wear is not kept): it is a bow half way through `hold::toward`'s swap into
/// the hotbar (bow-mobs wall 19).
pub fn bow_uses(w: &World) -> Option<i32> {
    let full = data::generated::item_props::max_damage(ItemKind::Bow);
    w.inventory
        .slots
        .iter()
        .filter(|(_, (k, _))| *k == ItemKind::Bow)
        .map(|(s, _)| w.inventory.uses_left(*s).unwrap_or(full))
        .chain(bow_on_cursor(w).then_some(full))
        .max()
}

// >>> string (76, wall 19): cold 47254904170 b07 aimed at a skeleton with its new bow on the
// cursor (the hold's swap into the hotbar); the next tick's bar read no bow ("no shot ... (NoBow)")
// and the skeleton was left alone.
/// Whether the bow is on the cursor (in no slot).
pub fn bow_on_cursor(w: &World) -> bool {
    w.inventory.carried.is_some_and(|(k, _)| k == ItemKind::Bow)
}
// <<< string

/// The nearest live never-fight kind within `flee_radius` of the feet.
pub fn creeper_near(w: &World, rules: &SurvivalRules) -> Option<(i32, f64)> {
    let body = w.body?;
    defend::creeper_within(w, rules, body.pos).map(|(id, _, d)| (id, d))
}

// >>> 76 (bow-mobs wall 21): cold 47272543955 b07 held a new bow and 2 arrows with four
// skeletons 5 to 24 off shooting it; under engage_health the melee left them all, the draw was
// barred at the retreat and danger lines, and nothing answered while health went 8.2 to 4.3.
// Answered at any health (47afac31), the bow cost the funnel and saved no one: three armed
// snapshot pairs (42 bots an arm) reached gear 4 against 10, with deaths 7 against 8 and arrow
// hits taken 46 against 40 (bow-mobs wall 21). So only under engage_health, where the melee
// leaves the shooter anyway.
/// Whether the bow answers shooter `foe`: `bow_answer` on, health under `engage_health` (the
/// melee leaves a shooter past `defend_radius` then: `defend::foe_except`), a `ranged` kind but
/// a blaze (the blaze fight is the rods' and is shot only in flight), seen, past `defend_radius`
/// and within `ranged_radius` and its shot range. Such a foe is shot (`shot_foe`, and the
/// volley takes the ticks of a running melee defend on it, `melee_cannot_reach`), and the bot's
/// own hurt (the danger and retreat lines, a Retreat stance) bars no draw at it: the volley is
/// the defence. Within `defend_radius` the melee has it again.
pub fn answers(w: &World, rules: &SurvivalRules, foe: i32) -> bool {
    let (Some(body), Some(e)) = (w.body, w.entities.get(&foe)) else {
        return false;
    };
    let d = dist(body.pos, e.pos);
    rules.bow_answer
        && !e.dead
        && rules.ranged.contains(&e.kind)
        && e.kind != EntityKind::Blaze
        && w.player.health.is_some_and(|h| h < rules.engage_health)
        // >>> approach 4 (bow-mobs wall 21): at or under the retreat line the defend's cover is
        // the defence, and a draw seen by a second shooter is a draw in a crossfire (cold
        // 47342435047 b04 drew at 12.6 out of its cover, 12.6 to 8.6, and at 15.2 with two
        // shooters on it, 15.6 to 12.1; seven of that race's eight dead died to arrows in a nest).
        && w.player.health.is_some_and(|h| h > defend::retreat_line(w, rules))
        && shooters_seeing(w) <= 1
        // <<< approach 4
        && d > rules.defend_radius.max(rules.bow_answer_min)
        && d <= rules.ranged_radius.min(max_range(e.kind, rules))
        && crate::seen::entity_id_seen(w, foe)
}
// <<< 76

// >>> 76 (bow-mobs wall 21, approach 4)
/// How many shooters in range see the body (`cover::shooters`, `cover::seen_body`): the cover's
/// own count.
pub fn shooters_seeing(w: &World) -> usize {
    let Some(body) = w.body else {
        return 0;
    };
    crate::cover::shooters(w)
        .iter()
        .filter(|eye| crate::cover::seen_body(w, &[**eye], body.pos))
        .count()
}
// <<< 76

/// What bars a draw on a `kind` foe `foe` now, in order; `None` when nothing does. `start`: a new
/// shot, which also wants health over the shooter retreat line, unless the bow `answers` it.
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
    let answer = answers(w, rules, foe);
    if !answer && defend::in_danger(w, rules) {
        return Some(Bar::Danger);
    }
    if start
        && !answer
        && w.player
            .health
            .is_some_and(|h| h <= defend::retreat_line(w, rules))
    {
        return Some(Bar::Hurt);
    }
    if let Some((id, d)) = creeper_near(w, rules) {
        return Some(Bar::Creeper(id, d));
    }
    if let Some(body) = w.body
        && let Some((id, d, _)) = fireball_in_line(w, body.pos)
    {
        return Some(Bar::Fireball(id, d));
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
    // >>> string (issue 76, 4d): no draw begun on a foe out of sight (the server tracks mobs
    // through rock).
    if start && !crate::seen::entity_id_seen(w, foe) {
        return Some(Bar::Unseen);
    }
    // <<< string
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
pub fn melee_cannot_reach(w: &World, rules: &SurvivalRules, d: &Defend, e: &Entity) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let eye_y = body.pos[1] + physics::EYE_HEIGHT;
    d.by_bow
        || d.no_way > 0
        || e.pos[1] - eye_y > defend::STRIKE_REACH
        || in_flight(w, e)
        // >>> 76 (bow-mobs wall 21)
        || (bow_uses(w).is_some() && bow::arrows(w) >= 1 && answers(w, rules, d.foe))
    // <<< 76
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
    /// A dodge under way in a defend begun for the bow: until this tick, along this yaw.
    pub dodging: Option<(u64, f64)>,
    /// Fireballs a dodge was begun for (each noted once).
    pub dodged: Vec<i32>,
    /// Shooters passed with a bow and an arrow held, noted once each (bow-mobs wall 12).
    pub passed: Vec<i32>,
    /// Wall 19: the foe of the last volley the bow on the cursor was counted for (noted once a
    /// foe), and the times.
    pub cursor_noted: Option<i32>,
    pub cursor_bows: u32,
    // >>> 76 (bow-mobs wall 21)
    /// Foes the volley took from a melee defend (`answers`), noted once a foe, and the count.
    pub answered_noted: Vec<i32>,
    pub answered: u32,
    /// The foe last noted with a player in the line (wall 23), and the count.
    pub player_noted: Option<i32>,
    pub player_lines: u32,
    // <<< 76
    /// Dodges begun by the volley.
    pub dodges: u32,
    /// Ticks a dodge found no safe step either side.
    pub dodge_stood: u32,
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
        self.let_go_as("let go", why);
    }

    /// Lets a draw go, noted as `volley: draw on <kind> <id> <how>`: a fireball's let-go has its
    /// own `how` so its firings count apart in the races (blaze fights among them).
    fn let_go_as(&mut self, how: &str, why: String) {
        if let Some(v) = self.doing.take()
            && matches!(v.stage, Stage::Draw { .. })
        {
            self.acts.push(Act::ReleaseUse);
            self.let_go += 1;
            self.note(
                format!("volley: draw on {:?} {} {how}", v.kind, v.target),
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
        if let Some(b) = bar(w, rules, d.foe, d.kind, refused, start).or_else(|| {
            (d.stance == defend::Stance::Retreat && !answers(w, rules, d.foe))
                .then_some(Bar::Retreat)
        }) {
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
            if let Bar::Fireball(id, far) = b {
                self.let_go_as(
                    "let go for a fireball",
                    format!(
                        "fireball {id} {far:.1} off, its line within {}",
                        clear_of_id(w, id)
                    ),
                );
                if d.by_bow {
                    return Some(self.dodge(w, d, id, far, tick));
                }
            } else {
                self.let_go(format!("{b:?}"));
            }
            self.dodging = None;
            return self.no_shot(d, tick, &format!("{b:?}"));
        }
        // >>> string (76, wall 19): the bow is held through its swap, and the count is kept.
        if bow_on_cursor(w)
            && !w.inventory.slots.values().any(|(k, _)| *k == ItemKind::Bow)
            && self.cursor_noted != Some(d.foe)
        {
            self.cursor_noted = Some(d.foe);
            self.cursor_bows += 1;
            self.note(
                "volley: the bow on the cursor, the hold goes on".to_owned(),
                format!("{:?} {}; {} times", d.kind, d.foe, self.cursor_bows),
            );
        }
        // <<< string
        if !rules.shot_only.contains(&e.kind) && !melee_cannot_reach(w, rules, d, e) {
            self.let_go("the melee reaches it".to_owned());
            return None;
        }
        self.dodging = None;
        let aim = aim_at(w, body.pos, e, max_range(e.kind, rules));
        // >>> 76 (bow-mobs wall 23): a player in the line, noted once a foe.
        if let Err(Miss::Blocked(c)) = &aim
            && player_cells(w).contains(c)
            && self.player_noted != Some(d.foe)
        {
            self.player_noted = Some(d.foe);
            self.player_lines += 1;
            self.note(
                format!("volley: a player in the line to {:?} {}", d.kind, d.foe),
                format!("at {c:?}: no draw through it; {} times", self.player_lines),
            );
        }
        // <<< 76
        let mut v = match (self.doing.take(), aim) {
            (None, Ok(a)) => {
                self.no_aim = 0;
                // >>> 76 (bow-mobs wall 21): a melee defend's foe shot back instead.
                if !d.by_bow && answers(w, rules, d.foe) && !self.answered_noted.contains(&d.foe) {
                    self.answered_noted.push(d.foe);
                    if self.answered_noted.len() > 64 {
                        self.answered_noted.remove(0);
                    }
                    self.answered += 1;
                    self.note(
                        format!(
                            "volley: the bow answers {:?} {} (the melee fight)",
                            d.kind, d.foe
                        ),
                        format!(
                            "{:.1} off, past defend_radius {}: shot back, not closed on; {} times",
                            a.range, rules.defend_radius, self.answered
                        ),
                    );
                }
                // <<< 76
                self.note(
                    format!("volley: aim at {:?} {}", d.kind, d.foe),
                    format!(
                        "from {:?}, {:.1} off, {:.1} over the eye, pitch {:.1}, yaw {:.1}, {} ticks of flight; {} arrows, the bow {:?} uses{}",
                        path::feet_cell(body.pos),
                        a.range,
                        e.pos[1] - (body.pos[1] + physics::EYE_HEIGHT),
                        a.pitch,
                        a.yaw,
                        a.ticks,
                        bow::arrows(w),
                        bow_uses(w),
                        if bow_on_cursor(w) {
                            " (the bow on the cursor)"
                        } else {
                            ""
                        }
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

    /// A fireball in line in a defend begun for the bow: the step out of its line (`defend`'s
    /// dodge, `DODGE_TICKS` along the side its line leaves the body on, or the other when no safe
    /// step lies that way); standing when neither is safe. The draw was let go already.
    fn dodge(
        &mut self,
        w: &World,
        d: &Defend,
        ball: i32,
        far: f64,
        tick: u64,
    ) -> (Controls, Option<Act>, DefendStatus) {
        let Some(body) = w.body else {
            return (Controls::default(), None, DefendStatus::Running);
        };
        let walk = |yaw: f64| Controls {
            forward: true,
            jump: body.horizontal_collision,
            yaw,
            ..Controls::default()
        };
        if let Some((until, yaw)) = self.dodging
            && tick < until
            && defend::safe_step(w, body.pos, yaw)
        {
            return (walk(yaw), None, DefendStatus::Running);
        }
        self.dodging = None;
        let side = fireball_in_line(w, body.pos).map_or([1.0, 0.0], |(_, _, s)| s);
        let yaw_of = |s: [f64; 2]| (-s[0]).atan2(s[1]).to_degrees().rem_euclid(360.0);
        let Some(yaw) = [side, [-side[0], -side[1]]]
            .into_iter()
            .map(yaw_of)
            .find(|y| defend::safe_step(w, body.pos, *y))
        else {
            self.dodge_stood += 1;
            if !self.dodged.contains(&ball) {
                self.dodged.push(ball);
                self.note(
                    format!("volley: no step out of fireball {ball}'s line"),
                    format!(
                        "{far:.1} off, fighting {:?} {}: no safe step either side, standing; {} times",
                        d.kind, d.foe, self.dodge_stood
                    ),
                );
            }
            return (Controls::default(), None, DefendStatus::Running);
        };
        self.dodging = Some((tick + defend::DODGE_TICKS, yaw));
        if !self.dodged.contains(&ball) {
            self.dodged.push(ball);
            if self.dodged.len() > 64 {
                self.dodged.remove(0);
            }
            self.dodges += 1;
            self.note(
                format!("volley: dodge fireball {ball}"),
                format!(
                    "{far:.1} off, its line within {} of the body, fighting {:?} {}: the draw let go, {} ticks along yaw {yaw:.0}; {} dodges",
                    clear_of_id(w, ball),
                    d.kind,
                    d.foe,
                    defend::DODGE_TICKS,
                    self.dodges
                ),
            );
        }
        (walk(yaw), None, DefendStatus::Running)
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
/// blaze in flight), or any `shot_only` kind (a ghast) within `shot_only_max_range`, not in
/// `hard` (ignored for any other reason: on the way home every ghast is), with a shot from where
/// the bot stands through cells seen open (no X-ray) and nothing barring a new draw.
// >>> 76 (bow-mobs wall 12): the main races of Dec 3 had two bots holding a bow and arrows
// with skeletons 14 to 27 off and no volley, and nothing in the ledger said why.
/// The nearest ranged foe within its shot range, with a bow and an arrow held, that `shot_foe`
/// does not take, not yet in `state.passed`, and why: the bar first, then the foe list's rule
/// (a ranged foe is shot only when out of melee reach, over the strike reach or shooting), then
/// the leave-alone, then no arrow path. `None` when none, or when it would be shot.
pub fn passed_shooter(
    w: &World,
    rules: &SurvivalRules,
    state: &VolleyState,
    soft: &[i32],
    hard: &[i32],
    tick: u64,
) -> Option<(i32, EntityKind, f64, String)> {
    if bow_uses(w).is_none() || bow::arrows(w) < 1 {
        return None;
    }
    let body = w.body?;
    let eye_y = body.pos[1] + physics::EYE_HEIGHT;
    let (d, id, kind) = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && rules.ranged.contains(&e.kind) && !state.passed.contains(id))
        .map(|(id, e)| (dist(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, k)| *d <= max_range(*k, rules))
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
    let e = w.entities.get(&id)?;
    let why = if let Some(b) = bar(w, rules, id, kind, state.refused(id, tick), true) {
        format!("barred: {b:?}")
    } else if !(soft.contains(&id)
        || e.pos[1] - eye_y > defend::STRIKE_REACH
        || in_flight(w, e)
        || answers(w, rules, id))
    {
        "not shooting, not over the strike reach, not out of melee reach, not answered".to_owned()
    } else if hard.contains(&id) {
        "left alone".to_owned()
    } else if let Err(m) = aim_at(w, body.pos, e, max_range(kind, rules)) {
        format!("no arrow path: {m:?}")
    } else {
        return None;
    };
    Some((id, kind, d, why))
}
// <<< 76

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
                && !hard.contains(id)
                && (rules.shot_only.contains(&e.kind)
                    || (rules.ranged.contains(&e.kind)
                        && (soft.contains(id)
                            || e.pos[1] - eye_y > defend::STRIKE_REACH
                            || in_flight(w, e)
                            || answers(w, rules, **id))))
        })
        .map(|(id, e)| (dist(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, k)| *d <= max_range(*k, rules))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter()
        .filter(|(_, id, kind)| bar(w, rules, *id, *kind, state.refused(*id, tick), true).is_none())
        .find(|(_, id, _)| {
            w.entities
                .get(id)
                .is_some_and(|e| aim_at(w, body.pos, e, max_range(e.kind, rules)).is_ok())
        })
        .map(|(_, id, k)| (id, k))
}
