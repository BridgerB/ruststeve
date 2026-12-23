//! Defence (issue 12d, brain/ruststeve/design/combat-and-pacing.md): the `defend` always-row, a
//! port of the core of clojurecraft's combat.clj. A hostile mob within `defend_radius`: face it,
//! hold the hardest-hitting weapon, strike when a full charge is ready, the look sent a tick before
//! the swing. Never fight under the danger line (the next two hits and a margin) and never fight a
//! creeper: back away from it instead, straight away, jumping what is in the way.

use data::EntityKind;
use physics::Controls;
use world::{Act, World};

use crate::hold::{self, Hold};
use crate::make::SurvivalRules;
use crate::walk::yaw_to;

/// Eye to the mob's middle within which it is struck (the client's 3-block entity reach).
pub const STRIKE_REACH: f64 = 3.0;
/// Blocks past the defence radius at which a fight or a retreat is over.
pub const CLEAR_MARGIN: f64 = 4.0;
/// The most a fight takes before it gives up and backs away (thirty seconds).
pub const FIGHT_TICKS: u64 = 600;
/// A fight that lands no hit for this long backs away instead (the progress invariant).
pub const NO_HIT_TICKS: u64 = 200;
/// A flee route is searched again when the foe has moved this far from where it was planned, or
/// this long after a search found none.
pub const FLEE_REPLAN_BLOCKS: i32 = 3;
pub const FLEE_RETRY_TICKS: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stance {
    Fight,
    /// Backing away: under the danger line, from a creeper, or a fight that went nowhere.
    Retreat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefendStatus {
    Running,
    /// The mob is dead or far enough.
    Done,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Defend {
    pub foe: i32,
    pub kind: EntityKind,
    pub stance: Stance,
    pub last_seen: [f64; 3],
    /// The tick the bot first faced it this approach (the look goes a tick before the swing).
    pub faced_at: Option<u64>,
    pub last_swing: Option<u64>,
    pub swings: u32,
    /// Strikes that took health off the foe (issue 16: the case file's swings landed).
    #[serde(default)]
    pub landed: u32,
    /// What the fight saw, for its note (the porting guide's CombatFrame, summed over the fight):
    /// the bot's health when it began, the foe's highest point over the bot's eye, and the ticks
    /// a blaze foe was charging a volley.
    #[serde(default)]
    pub health_start: Option<f32>,
    #[serde(default)]
    pub max_dy: f64,
    #[serde(default)]
    pub charged_ticks: u32,
    /// The mob's health when last struck, and the tick a strike last took some off.
    pub last_health: Option<f32>,
    pub last_hit_at: u64,
    pub started: u64,
    /// A retreat's route away, and the foe's cell it was planned from (wall 28).
    #[serde(default)]
    pub flee: Option<(crate::walk::Walk, crate::path::Cell)>,
    /// The tick the last flee route was searched (no route: straight away, a while).
    #[serde(default)]
    pub fled_at: Option<u64>,
    /// Steps not taken: a fight's close-in or a retreat's straight-away step held because lava
    /// was seen ahead or under the cell ahead, or the drop there was too deep (wall 29).
    #[serde(default)]
    pub held_back: u32,
    // >>> E2 (wall 12): steps by `away_step` from a creeper near.
    #[serde(default)]
    pub away_steps: u32,
    // <<< E2
    /// A retreat from a shooter: the walk to a cell none of them sees, and the tick cover was last
    /// looked for (blaze-fight wall 3).
    #[serde(default)]
    pub cover: Option<crate::walk::Walk>,
    #[serde(default)]
    pub covered_at: Option<u64>,
    /// Cover cells walked to this retreat.
    #[serde(default)]
    pub cover_tried: Vec<crate::path::Cell>,
    /// Ticks stepped away from a shooter in touch, and ticks a swing was held for a neutral mob
    /// in the sweep (blaze-fight walls 4 and 5): in the fight's note.
    #[serde(default)]
    pub kept_off: u32,
    // >>> close in (#168): a fight on a lone archer under fire, held to the danger line, and its
    // route in when the straight step is unsafe (`close_in`).
    #[serde(default)]
    pub closing: bool,
    /// Fortress-search wall 29 (#302): begun under fire (`Defend::under_fire`), so the foe is
    /// a shooter to this defend whatever `ranged` says: its reach is `ranged_radius` and its
    /// retreat goes to cover. A piglin is not in `ranged` (its sword is melee), and a defend on
    /// one 7.6 off ended the tick it began, past `defend_radius`, 34 times in 180 ticks (race
    /// 48391575498 lane 1), backing off straight until a sprint ran it into lava.
    #[serde(default)]
    pub fired_on: bool,
    /// Under fire, blocks this defend placed on a shooter's line where the bot stood
    /// (`cover::wall_block`), the tick the next may go, and whether the closed line was noted.
    #[serde(default)]
    pub wall_blocks: u32,
    #[serde(default)]
    pub wall_at: u64,
    #[serde(default)]
    pub wall_closed: bool,
    #[serde(default)]
    pub close_walk: Option<crate::walk::Walk>,
    /// Routes in walked, and the tick the last was searched.
    #[serde(default)]
    pub close_routes: u32,
    #[serde(default)]
    pub close_routed_at: Option<u64>,
    // <<< close in
    /// A dodge under way (until this tick, along this yaw), the fireballs already answered, and
    /// how many dodges the fight made (blaze-fight wall 7).
    #[serde(default)]
    pub dodging: Option<(u64, f64)>,
    #[serde(default)]
    pub dodged: Vec<i32>,
    #[serde(default)]
    pub dodges: u32,
    /// Of those, the fireballs whose velocity the server had sent.
    #[serde(default)]
    pub dodges_known: u32,
    /// Ticks a ready swing has waited for the fall, and the swings sent falling (wall 8).
    #[serde(default)]
    pub crit_wait: u32,
    #[serde(default)]
    pub falling_swings: u32,
    // >>> crit (74)
    /// The tick (this fight's clock) a swing of the foe at the bot was last seen: its arm swing
    /// (`animate` 0, `Entity::swung_at`) or a hit on the bot by its kind (`World::hits`).
    #[serde(default)]
    pub foe_swing_at: Option<u64>,
    /// The server ticks of the foe's last arm swing and of the last hit by its kind, as last
    /// read, and this fight's tick they were read at: a change is a new swing.
    #[serde(default)]
    pub foe_marks: (Option<u64>, Option<u64>, Option<u64>),
    // <<< crit (74)
    /// The walk to the fight post, when it was last looked for, and whether this tick walked it
    /// (no dodge then: the route is the safe way).
    #[serde(default)]
    pub post: Option<crate::walk::Walk>,
    #[serde(default)]
    pub posted_at: Option<u64>,
    /// The spawner the fight is anchored to, once looked up (`Some(None)`: none near).
    #[serde(default)]
    pub spawner: Option<Option<crate::path::Cell>>,
    #[serde(default)]
    pub walking_post: bool,
    /// Times the walk to the post was refused for the shooters seeing the deck (#219).
    #[serde(default)]
    pub post_refused: u32,
    /// Swings sent in passing, outside the fight's own swing (wall 12).
    #[serde(default)]
    pub passing_swings: u32,
    /// Steps taken on the deck toward a blaze rod lying there, its foe out of reach.
    #[serde(default)]
    pub rod_steps: u32,
    /// Steps taken on the deck away from fire beside the feet (wall 18).
    #[serde(default)]
    pub fire_steps: u32,
    /// Ticks the fight held sneak at a lava edge (the planner sets it: issue 19, eyes-home wall 27).
    #[serde(default)]
    pub edge_sneak_ticks: u32,
    /// Steps held because fire lay ahead (wall 11).
    #[serde(default)]
    pub fire_held: u32,
    /// The fight gave its foe up with health whole: it ends, and the next foe is taken.
    #[serde(default)]
    pub given_up: bool,
    /// Ticks in a row a shooter's fight has had no way to its foe.
    #[serde(default)]
    pub no_way: u32,
    /// The foe a "close in held" note was written for (#328): one note a foe.
    #[serde(default)]
    pub held_note_at: Option<i32>,
    /// The rods held, a blaze in touch was struck in this defend (wall 17, noted once).
    #[serde(default)]
    pub touch_after_rods: bool,
    /// fx-late (blaze defend): a retreat's strikes at a blaze in touch, the first noted.
    #[serde(default)]
    pub touch_strikes: u32,
    #[serde(default)]
    pub sweeps_held: u32,
    /// What the fight did that the ledger should hold, taken by the planner each tick.
    #[serde(default)]
    pub notes: Vec<String>,
    // >>> 76 (volley; sprint wall L2)
    /// Begun for the bow (`volley::shot_foe`): a shooter the melee loop leaves, shot.
    #[serde(default)]
    pub by_bow: bool,
    /// Times a creeper within `flee_radius` took the defend from another foe (sprint wall L2).
    #[serde(default)]
    pub creeper_ranks: u32,
    /// #168: the trial spawner a shooter retreat runs from (its centre), while its alarm holds
    /// (`trial::alarm`): no fight, no cover, away from the spawner past `trial::CLEAR`.
    #[serde(default)]
    pub trial_from: Option<[f64; 3]>,
    /// #168: shooter defends turned to leave a trial chamber, noted "trial: away from".
    #[serde(default)]
    pub trial_turns: u32,
    /// Of `dodges`, the ghast fireballs stepped out of (bow-mobs wall 3).
    #[serde(default)]
    pub large_dodges: u32,
    // <<< 76
    // >>> strafe (70)
    /// Ticks in a row a retreat's route was held with a never-fought foe inside `NEVER_CLOSE`
    /// but past `route_held_within` (wall L3's flip): noted once when the hold ends.
    #[serde(default)]
    pub route_held: u32,
    /// A retreat's way out of a pocket with no route away (wall L3: a dig, a wall, a pillar).
    #[serde(default)]
    pub way_out: crate::retreat_out::WayOut,
    /// The pressing foe a switch was last held against while a never-fought foe stood within
    /// `flee_radius` (wall L4): its note is written once a foe.
    #[serde(default)]
    pub held_for: Option<i32>,
    /// The pressing foe a switch was last refused to because it stood no nearer than the
    /// defend's own (#171): its note is written once a foe.
    #[serde(default)]
    pub kept_for: Option<i32>,
    /// Where a held-back retreat's stall was last marked (wall L6): reset by a gain or a blow.
    #[serde(default)]
    pub stall: Option<StallMark>,
    // <<< strafe (70)
    /// #178: a never-fought foe's standoff mark (`standoff_ends`), and the foe's distance when
    /// the standoff ended the retreat (the planner holds the foe while it stays out there).
    #[serde(default)]
    pub standoff: Option<StallMark>,
    #[serde(default)]
    pub standoff_left: Option<f64>,
    /// The nearest the foe came since the standoff's mark, where it stood at the mark, and
    /// whether it has moved `retreat_stall_gain` from there since.
    #[serde(default)]
    pub standoff_low: f64,
    #[serde(default)]
    pub standoff_foe: [f64; 3],
    #[serde(default)]
    pub standoff_foe_moved: bool,
    /// A still foe left inside the blast reach: where it stood (its hold breaks if it moves).
    #[serde(default)]
    pub standoff_at: Option<[f64; 3]>,
    // >>> footwork (75)
    /// The side the fight circles its foe to: turned when that way is shut.
    #[serde(default)]
    pub side: crate::footwork::Side,
    /// The last footing's move (a change of it is noted) and what the footing did this fight.
    #[serde(default)]
    pub foot: Option<crate::footwork::Move>,
    #[serde(default)]
    pub foot_counts: FootCounts,
    /// The last footing went up a step (75c): its note is at the start of each.
    #[serde(default)]
    pub foot_climb: bool,
    /// The shield wanted up against a melee blow this tick, toward this yaw: the planner hands
    /// it to the shield (`shield::Duty::guard`).
    #[serde(default)]
    pub guard_yaw: Option<f64>,
    /// A dig-in under way or done (`dig_in`), whether one failed this defend (no second), the
    /// ticks held in the shaft, and whether the swarm's retreat was noted.
    #[serde(default)]
    pub dig_in: Option<crate::dig_in::DigIn>,
    #[serde(default)]
    pub dig_in_failed: bool,
    #[serde(default)]
    pub dug_in_ticks: u32,
    #[serde(default)]
    pub swarm_noted: bool,
    /// Ticks in a row an approaching foe out of reach has been let come.
    #[serde(default)]
    pub let_come: u64,
    /// A crowd kept the fight from letting its foe come (noted once).
    #[serde(default)]
    pub crowd_noted: bool,
    /// 75e: the foe blaze's touch clock (`footwork::BlazeClock`), the last blaze touch on the bot
    /// read (its tick, and whether a read was made), and the stays in its touch while it is spent:
    /// episodes, ticks, and whether one runs.
    #[serde(default)]
    pub blaze_clock: crate::footwork::BlazeClock,
    #[serde(default)]
    pub blaze_touch_read: (Option<u64>, bool),
    #[serde(default)]
    pub touch_stays: u32,
    #[serde(default)]
    pub touch_stay_ticks: u32,
    #[serde(default)]
    pub touch_staying: bool,
    /// 75i: the burn's line was noted this defend.
    #[serde(default)]
    pub burn_noted: bool,
    // <<< footwork (75)
}

// >>> footwork (75)
/// Ticks a foe out of reach is let come before it is closed in on: a zombie covers the last block
/// and a half in about 13 (0.12 a tick, config/footwork.toml); three times that.
const LET_COME_TICKS: u64 = 40;

/// What a fight's footing did (`footwork::choose`), for the fight's note: ticks of each move
/// in the foe's reach, the episodes of each (a change into it), and the blows the foe's kind
/// landed on the bot while the fight was in reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FootCounts {
    pub back_ticks: u32,
    pub backs: u32,
    pub circle_ticks: u32,
    pub circles: u32,
    pub guard_ticks: u32,
    pub guards: u32,
    pub stand_ticks: u32,
    pub stands: u32,
    pub taken: u32,
    /// Back moves up a step (`Footing::climb`, 75c): ticks and episodes.
    #[serde(default)]
    pub climb_ticks: u32,
    #[serde(default)]
    pub climbs: u32,
}
// <<< footwork (75)

// >>> strafe (70): wall L6
/// A held-back retreat's mark (wall L6): the tick, the foe's distance, the feet, the bot's health
/// and the blows landed then. A gain of `retreat_stall_gain` on the distance or the feet, or a
/// blow either way, marks again; `retreat_stall_ticks` from the mark with none ends the retreat.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StallMark {
    pub tick: u64,
    pub d: f64,
    pub feet: [f64; 3],
    pub health: Option<f32>,
    pub landed: u32,
}
// <<< strafe (70)

/// A blaze's box (vanilla `EntityType.BLAZE`: 0.6 wide, 1.8 high).
const SHOOTER_HALF_WIDTH: f64 = 0.3;
const SHOOTER_HEIGHT: f64 = 1.8;
/// How many cover cells are tried for a route a look.
const COVER_TRIES: usize = 4;

/// From `eye` to the nearest point of the box of a mob standing at `pos`: what the client's
/// reach is measured to (its crosshair ray meets the box), where `middle` is 0.9 up the box.
pub fn box_distance(eye: [f64; 3], pos: [f64; 3]) -> f64 {
    box_distance_sized(eye, pos, SHOOTER_HALF_WIDTH, SHOOTER_HEIGHT)
}

/// An enderman's box (vanilla `EntityType.ENDERMAN`: 0.6 wide, 2.9 high): the hunt's strike reach
/// is measured to it (issue 18f), not to the blaze's 1.8.
pub const ENDERMAN_HALF_WIDTH: f64 = 0.3;
pub const ENDERMAN_HEIGHT: f64 = 2.9;

/// `box_distance` to the box of a mob of `kind`: an enderman's 2.9-high box, else the blaze's.
pub fn box_distance_of(eye: [f64; 3], pos: [f64; 3], kind: EntityKind) -> f64 {
    if kind == EntityKind::Enderman {
        box_distance_sized(eye, pos, ENDERMAN_HALF_WIDTH, ENDERMAN_HEIGHT)
    } else {
        box_distance(eye, pos)
    }
}

fn box_distance_sized(eye: [f64; 3], pos: [f64; 3], half: f64, height: f64) -> f64 {
    let near = [
        eye[0].clamp(pos[0] - half, pos[0] + half),
        eye[1].clamp(pos[1], pos[1] + height),
        eye[2].clamp(pos[2] - half, pos[2] + half),
    ];
    distance(eye, near)
}

/// Whether a cell stops a line of sight: a full block seen, or a cell never seen exposed (strict
/// no X-ray: what was not seen counts as rock).
fn blocks_sight(w: &World, c: crate::path::Cell) -> bool {
    crate::cast::seen(w, c)
        .is_none_or(|k| data::generated::shapes::collision(k) == Some(data::types::Collision::Full))
}

/// Whether the line from `from` to `to` crosses no sight-stopping cell.
pub fn sight(w: &World, from: [f64; 3], to: [f64; 3]) -> bool {
    !crate::scoop::ray_cells(from, to)
        .into_iter()
        .any(|c| blocks_sight(w, c))
}

/// A shooter of this kind strikes by touch too, within this of its target, feet to feet: a blaze
/// hits once a second inside 2 blocks (vanilla `BlazeAttackGoal`: `distanceToSqr < 4`), for 3.6 in
/// iron armour. The fight keeps this far off and strikes from its own reach of 3.
pub const KEEP_OFF: f64 = 2.4;
/// fx-late (blaze defend): past `KEEP_OFF` by up to this, a blaze already struck in touch, or
/// one whose blow landed within `BLOW_TICKS`, stays in touch. Lane 4 of race 48235950907: Blaze
/// 20 drifted 2.2 to 2.4 off and each defend was "in touch struck", then "left alone", ended
/// after 0 ticks, three times in 40 ticks, while its blows took 12.9 health to 2.1.
pub const TOUCH_HOLD: f64 = 1.0;
/// Ticks a blaze's blow (`mob_attack`) keeps a near blaze in touch: its blows come once a second.
pub const BLOW_TICKS: u64 = 40;
/// Whether a live blaze is within `KEEP_OFF` of the feet: in touch. A shield raised then holds
/// the bot still (its controls stop any step not toward the threat) and drops the strike, and the
/// blaze touches it every second: in the whole-stage model with the shield the touch was the top
/// direct damage, 11 to 65 health a run, and the three shield seeds that died died to it (probe
/// 45357767095). The defend's keep-off step and its strike go first (blaze-fight wall 19).
pub fn blaze_in_touch(w: &World) -> bool {
    w.body.is_some_and(|b| {
        w.entities
            .values()
            .any(|e| !e.dead && e.kind == EntityKind::Blaze && distance(b.pos, e.pos) < KEEP_OFF)
    })
}

/// A sweep's reach round the mob struck (the game's sweep takes every mob within a block of the
/// target's box and 3 of the player), with a margin.
pub const SWEEP_NEAR: f64 = 2.0;

/// Whether a step along `yaw` is one a shooter's fight may take: the cells 0.9 and 1.7 ahead hold
/// no lava and no fire at the feet or head, and have a seen floor right under them or one block
/// down, with no lava there. Stricter than `safe_ahead` (which allows a three-block drop): two
/// bots walked off fortress bridges into lava closing in on a blaze and a skeleton, and one
/// walked back into the fire it had just left 13 times (race 45336326999). An unseen cell is
/// rock, as everywhere.
pub fn safe_step(w: &World, pos: [f64; 3], yaw: f64) -> bool {
    let rad = yaw.to_radians();
    let seen = |c: crate::path::Cell| crate::cast::seen(w, c);
    let bad = |c: crate::path::Cell| {
        matches!(
            seen(c),
            Some(data::BlockKind::Lava | data::BlockKind::Fire | data::BlockKind::SoulFire)
        )
    };
    let floor = |c: crate::path::Cell| {
        seen(c).is_none_or(|k| {
            data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
        })
    };
    [0.9, 1.7].into_iter().all(|far| {
        let c =
            crate::path::feet_cell([pos[0] - rad.sin() * far, pos[1], pos[2] + rad.cos() * far]);
        let under = (c.0, c.1 - 1, c.2);
        let under2 = (c.0, c.1 - 2, c.2);
        !bad(c)
            && !bad((c.0, c.1 + 1, c.2))
            && !bad(under)
            && (floor(under) || (!bad(under2) && floor(under2)))
    })
}

/// A drop this deep or deeper ahead holds a step: three blocks of fall cost no health.
const DROP_HELD: i32 = 4;

/// Whether a step forward along `yaw` from `body` is safe: no lava seen in the cell ahead at the
/// feet or the head, or in the cells under it down to `DROP_HELD`, and a seen floor within
/// `DROP_HELD`. Strict no X-ray: an unseen cell counts as rock (a floor, no lava). The raw
/// forward steps of a fight's close-in and a retreat with no route were the only moves that did
/// not ask: 15 of 19 lava and fire deaths in races 44052153072 and 44052157794 came within 300
/// ticks of a defend.
// >>> E2 (wall 12)
/// Within this of a never-fought kind (a creeper's fuse starts at 3), the retreat steps by
/// `away_step`, not by a route from where the mob was.
pub const NEVER_CLOSE: f64 = 6.0;

/// The yaw of the step, of sixteen round the body, that most opens the distance from `foe`: a
/// point 1.2 ahead whose feet and head cells are open, on a floor (`safe_ahead`: no lava, no
/// drop past `DROP_HELD`), and farther from the foe than the body by 0.3 or more. `None` when
/// none is.
pub fn away_step(w: &World, body: &physics::Body, foe: [f64; 3]) -> Option<f64> {
    let now = distance(body.pos, foe);
    let mut cells = crate::path::Cells::new(w);
    (0..16)
        .map(|i| f64::from(i) * 22.5)
        .filter_map(|yaw| {
            let rad = yaw.to_radians();
            let p = [
                body.pos[0] - rad.sin() * 1.2,
                body.pos[1],
                body.pos[2] + rad.cos() * 1.2,
            ];
            let c = crate::path::feet_cell(p);
            let open = cells.at(c) != crate::path::Class::Solid
                && cells.at((c.0, c.1 + 1, c.2)) != crate::path::Class::Solid;
            let gain = distance(p, foe) - now;
            (open && gain >= 0.3 && safe_ahead(w, body, yaw)).then_some((gain, yaw))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, yaw)| yaw)
}

// >>> strafe (70): wall L3, never into a dead end.
/// `away_step` whose step has ground that runs on `run` steps farther from `foe` past it
/// (`path::open_run`, `Goal::AwayOpen`'s own test): away steps walked a bot into a corridor's
/// dead end while the creeper came on behind (70-parity's corridor tests; b12's pocket). `None`
/// when no step of the sixteen has such a run: the retreat then routes, or finds its way out.
pub fn away_step_open(w: &World, body: &physics::Body, foe: [f64; 3], run: u32) -> Option<f64> {
    let now = distance(body.pos, foe);
    let start = crate::path::feet_cell(body.pos);
    let foe_cell = crate::path::feet_cell(foe);
    let mut cells = crate::path::Cells::new(w);
    (0..16)
        .map(|i| f64::from(i) * 22.5)
        .filter_map(|yaw| {
            let rad = yaw.to_radians();
            let p = [
                body.pos[0] - rad.sin() * 1.2,
                body.pos[1],
                body.pos[2] + rad.cos() * 1.2,
            ];
            let c = crate::path::feet_cell(p);
            let open = cells.at(c) != crate::path::Class::Solid
                && cells.at((c.0, c.1 + 1, c.2)) != crate::path::Class::Solid;
            let gain = distance(p, foe) - now;
            (open
                && gain >= 0.3
                && safe_ahead(w, body, yaw)
                && crate::path::open_run(&mut cells, c, foe_cell, run, start))
            .then_some((gain, yaw))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, yaw)| yaw)
}
// <<< strafe (70)
// <<< E2

pub(crate) fn safe_ahead(w: &World, body: &physics::Body, yaw: f64) -> bool {
    let rad = yaw.to_radians();
    let ahead = [
        body.pos[0] - rad.sin() * 0.9,
        body.pos[1],
        body.pos[2] + rad.cos() * 0.9,
    ];
    let cell = crate::path::feet_cell(ahead);
    let lava = |c: crate::path::Cell| crate::cast::seen(w, c) == Some(data::BlockKind::Lava);
    if lava(cell) || lava((cell.0, cell.1 + 1, cell.2)) {
        return false;
    }
    for down in 1..=DROP_HELD {
        let c = (cell.0, cell.1 - down, cell.2);
        if lava(c) {
            return false;
        }
        let floor = crate::cast::seen(w, c).is_none_or(|k| {
            data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
        });
        if floor {
            return true;
        }
    }
    false
}

/// Whether a wall two blocks high stands in the cell 0.9 ahead along `yaw`: a step there is
/// stopped, and the body slides along it (#328). Seen blocks only.
fn walled_ahead(w: &World, body: &physics::Body, yaw: f64) -> bool {
    let rad = yaw.to_radians();
    let cell = crate::path::feet_cell([
        body.pos[0] - rad.sin() * 0.9,
        body.pos[1],
        body.pos[2] + rad.cos() * 0.9,
    ]);
    let solid = |c: crate::path::Cell| {
        crate::cast::seen(w, c).is_some_and(|k| {
            data::generated::shapes::collision(k) == Some(data::types::Collision::Full)
        })
    };
    solid(cell) && solid((cell.0, cell.1 + 1, cell.2))
}

/// Whether a cell has a fall beside it: a neighbour column with no floor (seen, or never seen)
/// within three blocks under the cell's own. The top of a bridge's rail is such a cell: a bot
/// took cover on one, was struck there and fell to its death (race 45343424571, at
/// (127, 62, 165)).
pub fn edge(w: &World, c: crate::path::Cell) -> bool {
    let floor = |n: crate::path::Cell| {
        crate::cast::seen(w, n).is_none_or(|k| {
            data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
        })
    };
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dz)| !(0..=4).any(|down| floor((c.0 + dx, c.1 - down, c.2 + dz))))
}

/// Cells each way from a spawner its deck is taken to reach, and blocks from the feet within
/// which a spawner seen makes the fight a fight from its deck.
pub const POST_CELLS: i32 = 2;
pub const POST_RANGE: f64 = 24.0;

/// Whether `c` is on the spawner's deck: at the spawner's own level, within `POST_CELLS` of it
/// each way, and not the spawner.
pub fn on_post(c: crate::path::Cell, spawner: crate::path::Cell) -> bool {
    c.1 == spawner.1
        && (c.0 - spawner.0).abs() <= POST_CELLS
        && (c.2 - spawner.2).abs() <= POST_CELLS
        && c != spawner
}

/// Whether a straight dig from `feet` toward the deck cell `c` (the heading `Plan::dig_toward`
/// takes: the longer of the two plane axes, held for six-block legs) keeps off the spawner `sp`:
/// false when the spawner lies on that line ahead of the feet at any height, since stairs climb or
/// fall a block a step and a leg can overshoot its cell (gen-g4 wall 16: a pillar deck's spawner
/// was dug away by such stairs in the nether_walls pillar test).
pub fn dig_line_clear(
    feet: crate::path::Cell,
    c: crate::path::Cell,
    sp: crate::path::Cell,
) -> bool {
    let (dx, dz) = (c.0 - feet.0, c.2 - feet.2);
    if dx.abs() >= dz.abs() {
        let s = if dx == 0 { 1 } else { dx.signum() };
        !(sp.2 == feet.2 && (sp.0 - feet.0) * s > 0)
    } else {
        !(sp.0 == feet.0 && (sp.2 - feet.2) * dz.signum() > 0)
    }
}

/// The fight post (blaze-fight wall 10): the standable cells of the spawner's deck with no fall
/// beside them and no fire in them, nearest `toward` first. A blaze stays where it spawns and a
/// spawner spawns within 4 blocks of itself, so from these cells every spawn is within a strike
/// of 3 (vanilla `BlazeAttackGoal.tick` moves at its target only within 2 blocks or for 5 ticks
/// after losing sight; probe 45344729907). Seen blocks only.
pub fn post_cells(
    w: &World,
    spawner: crate::path::Cell,
    toward: [f64; 3],
) -> Vec<crate::path::Cell> {
    let mut cells = crate::path::Cells::new(w);
    let mut out: Vec<(i64, crate::path::Cell)> = Vec::new();
    for dx in -POST_CELLS..=POST_CELLS {
        for dz in -POST_CELLS..=POST_CELLS {
            let c = (spawner.0 + dx, spawner.1, spawner.2 + dz);
            if on_post(c, spawner) && cells.standable(c) && !fire_near(w, c) && !edge(w, c) {
                let d = [
                    f64::from(c.0) + 0.5 - toward[0],
                    f64::from(c.2) + 0.5 - toward[2],
                ];
                out.push((((d[0] * d[0] + d[1] * d[1]) * 100.0) as i64, c));
            }
        }
    }
    out.sort();
    out.into_iter().map(|(_, c)| c).collect()
}

/// Shooters in sight of a deck cell over which the fight does not walk onto it (#219): the
/// shield faces one blaze and a second is struck or dodged, but race 49041659963's blaze fire
/// deaths stood on or by the deck with 4 to 6 shooters seeing them (lane 5 b09: fireballs from the
/// side landed 5.0 each with the shield up against "1 threats"), and #219's lead case
/// (race 48972427419 lane 4 b12) rested out of sight of 8, healed to 17.2, was walked back to the
/// post under the same 8 and was dead 460 ticks later.
pub const POST_EYES: usize = 2;

/// The deck cells (`post_cells`, nearest `toward` first) that at most `POST_EYES` of `eyes`
/// see, and the fewest eyes on any deck cell (`None` with no deck cell at all).
pub fn open_post_cells(
    w: &World,
    spawner: crate::path::Cell,
    toward: [f64; 3],
    eyes: &[[f64; 3]],
) -> (Vec<crate::path::Cell>, Option<usize>) {
    let mut fewest: Option<usize> = None;
    let mut open = Vec::new();
    for c in post_cells(w, spawner, toward) {
        let n = crate::cover::eyes_on(w, eyes, c);
        fewest = Some(fewest.map_or(n, |f| f.min(n)));
        if n <= POST_EYES {
            open.push(c);
        }
    }
    (open, fewest)
}

/// The blaze rod lying on the spawner's deck nearest `pos` (its feet's cell on the deck), not
/// under the feet already. A fight never ends while blazes are about, so a rod dropped on the deck
/// two cells off lay there: three were picked up only at tick 8,220, the first time no defend ran
/// (race 45347052453 lane 0, "pick up a rod at (130, 64, 157)", 4 to 7 at once).
pub fn rod_on_deck(w: &World, spawner: crate::path::Cell, pos: [f64; 3]) -> Option<[f64; 3]> {
    let feet = crate::path::feet_cell(pos);
    w.entities
        .values()
        .filter(|e| !e.dead && e.item().is_some_and(|(k, _)| k == data::ItemKind::BlazeRod))
        .map(|e| e.pos)
        .filter(|p| {
            let c = crate::path::feet_cell(*p);
            on_post(c, spawner) && (c.0, c.2) != (feet.0, feet.2)
        })
        .min_by(|a, b| distance(*a, pos).total_cmp(&distance(*b, pos)))
}

/// Fire seen in `c` or any of the eight cells round it, at the feet or the head: a body in `c`
/// can touch it. The deck burns where fireballs land; bots fought beside the fire and stepped
/// into it, "escape-fire" and "out of the fire" in the same tick over and over, 19 in_fire hits
/// in one real bot's last minute (race 45350933958 lane 0).
pub fn fire_near(w: &World, c: crate::path::Cell) -> bool {
    (-1..=1).any(|dx| {
        (-1..=1).any(|dz| {
            (0..=1).any(|dy| {
                matches!(
                    crate::cast::seen(w, (c.0 + dx, c.1 + dy, c.2 + dz)),
                    Some(data::BlockKind::Fire | data::BlockKind::SoulFire)
                )
            })
        })
    })
}

/// Every mob of `kind` out of a strike's reach of the eye, measured to its box as the game
/// does (gen-g4 wall 16: after a "no way to" give-up, these wait while the bot is unhurt; one
/// in reach is still fought).
pub fn out_of_reach_of_kind(w: &World, kind: EntityKind) -> Vec<i32> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    w.entities
        .iter()
        .filter(|(_, e)| e.kind == kind && box_distance_of(eye, e.pos, kind) > STRIKE_REACH)
        .map(|(id, _)| *id)
        .collect()
}

/// The blaze spawner seen nearest the feet, within `POST_RANGE`.
pub fn spawner_near(w: &World) -> Option<crate::path::Cell> {
    let body = w.body?;
    world::stage::kind_near(w, data::BlockKind::Spawner, 2)
        .into_iter()
        .map(|c| {
            let at = [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
            (distance(body.pos, at), c)
        })
        .filter(|(d, _)| *d <= POST_RANGE)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, c)| c)
}

/// Fire in the cell 0.9 ahead along `yaw`, at the feet or the head.
pub(crate) fn fire_ahead(w: &World, pos: [f64; 3], yaw: f64) -> bool {
    let rad = yaw.to_radians();
    let c = crate::path::feet_cell([pos[0] - rad.sin() * 0.9, pos[1], pos[2] + rad.cos() * 0.9]);
    [c, (c.0, c.1 + 1, c.2)].into_iter().any(|c| {
        matches!(
            crate::cast::seen(w, c),
            Some(data::BlockKind::Fire | data::BlockKind::SoulFire)
        )
    })
}

/// Is this kind of mob hostile (the game's `monster` category)?
pub fn hostile(kind: EntityKind) -> bool {
    data::generated::mobs::MOBS
        .iter()
        .any(|m| m.entity == kind && m.category == data::generated::mobs::MobCategory::Monster)
}

/// Kinds never taken as a foe, provoked or not (issue 17: never a swing at an enderman; one that
/// is provoked is answered by the pocket, `Plan::ender_threat`: 40 health and 7 a hit, in the
/// open the bot loses).
pub const NEVER_FOE: &[EntityKind] = &[
    EntityKind::Enderman,
    // >>> E5 (issue 20g): the dragon is the fight's own (`dragon`), struck from behind its body
    // only; the defend's chase took clojurecraft's bot off its stand into the head.
    EntityKind::EnderDragon,
    // <<< E5
];

fn middle(p: [f64; 3]) -> [f64; 3] {
    [p[0], p[1] + 0.9, p[2]]
}

pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The nearest live hostile within `radius` of the feet.
pub fn nearest_foe(w: &World, radius: f64) -> Option<(i32, EntityKind)> {
    nearest_foe_except(w, radius, &[]).map(|(id, k, _)| (id, k))
}

/// `nearest_foe` without the ids in `except`, with its distance.
pub fn nearest_foe_except(
    w: &World,
    radius: f64,
    except: &[i32],
) -> Option<(i32, EntityKind, f64)> {
    let body = w.body?;
    w.entities
        .iter()
        .filter(|(id, e)| !e.dead && hostile(e.kind) && !except.contains(id))
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= radius)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(d, id, k)| (id, k, d))
}

/// The foe to answer: the nearest hostile within `defend_radius`, else the nearest mob that
/// shoots within `ranged_radius`.
/// `ignored`: ranged foes a fight landed nothing on lately (out of reach behind rock), left alone
/// unless they come within `defend_radius` (wall 30).
pub fn foe(w: &World, rules: &SurvivalRules, ignored: &[i32]) -> Option<(i32, EntityKind)> {
    foe_except(w, rules, ignored, &[])
}

// >>> sight (issue 76, the sight rule): a foe is chosen only when seen; a mob unseen within
// hearing (`seen::HEARING`) is fought only when it is already in reach, struck where the bot
// stands, never walked to (main's ruling: defend in place, wall off or flee, never path toward).
fn sight_or_reach(w: &World, body: &physics::Body, e: &world::Entity) -> bool {
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    crate::seen::entity_seen(w, e)
        || (distance(eye, e.pos) <= STRIKE_REACH
            && distance(body.pos, e.pos) <= crate::seen::HEARING)
}
// <<< sight

/// `foe`, never a mob of `never`'s kinds, hit or not (issue 18: in the hunt a magma cube is
/// never fought: a no-heal bot loses every trade, and the hunt seals a pocket instead; race
/// 45586888479 lane 2 was hit by one and then fought it as "provoked").
pub fn foe_except(
    w: &World,
    rules: &SurvivalRules,
    ignored: &[i32],
    never: &[EntityKind],
) -> Option<(i32, EntityKind)> {
    foe_except_held(w, rules, ignored, never, &[])
}

/// #178: the line a standoff's hold keeps its foe past: the nearest it came, less
/// `retreat_stall_gain`, and past `standoff_min` (a creeper's blast reach); a still foe left
/// inside the blast reach, past `fuse_range` plus the gain.
pub fn standoff_line(rules: &SurvivalRules, low: f64) -> f64 {
    let floor = if low < rules.standoff_min {
        rules.fuse_range + rules.retreat_stall_gain
    } else {
        rules.standoff_min
    };
    (low - rules.retreat_stall_gain).max(floor)
}

/// `foe_except`, with the never-fought foes `held` after a standoff (#178, `Plan::standoff_held`)
/// not fled from: the planner breaks a hold once its foe closes, so a held id here is out.
pub fn foe_except_held(
    w: &World,
    rules: &SurvivalRules,
    ignored: &[i32],
    never: &[EntityKind],
    held: &[i32],
) -> Option<(i32, EntityKind)> {
    let body = w.body?;
    // A kind never fought (a creeper) first, from farther out: backed away from before its fuse.
    let flee = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && rules.never_fight.contains(&e.kind) && !held.contains(id))
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= rules.flee_radius)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id, k)| (id, k));
    if flee.is_some() {
        return flee;
    }
    // A neutral kind only once one of its kind has hit the bot: striking a zombified piglin
    // angers its group, and 11 of 112 bots of the first nether race died to piglins after
    // "defend ZombifiedPiglin" (docs/problems/fortress.md wall 2).
    let near = w
        .entities
        .iter()
        .filter(|(id, e)| {
            !e.dead
                && hostile(e.kind)
                && !NEVER_FOE.contains(&e.kind)
                && !never.contains(&e.kind)
                // >>> barter (82): a calm piglin is no foe while a `#piglin_safe_armor` piece is
                // worn (the jar: any golden piece keeps it neutral; parity 46184956418); a brute
                // or an aggressive piglin always is. Noted once a piglin by `barter_step`.
                && !crate::barter::calm_with_gold(w, e)
                // <<< barter
                // Issue 76 (bow-mobs wall 3): a shot_only kind (a ghast, a Monster) is the bow's
                // alone, never a melee foe, not even in touch: `volley::shot_foe` takes it.
                && !rules.shot_only.contains(&e.kind)
                && (!rules.neutral.contains(&e.kind) || provoked(w, e.kind))
                // A foe a fight never struck nor was hurt by (a spider in a pit 4.5 under the eye,
                // fought 96 times: blaze wall 15) waits, unless its kind hits the bot.
                && (!ignored.contains(id)
                    || (provoked(w, e.kind) && !rules.ranged.contains(&e.kind))
                    // A blaze in touch is never out of reach, ignored or not: a blaze left alone
                    // 600 ticks after a retreat that landed nothing stood in touch with no defend
                    // (review of bba8161; the touch was the model's top damage with the shield).
                    // The rods held too: one in touch follows the leave walk (wall 17).
                    || (e.kind == EntityKind::Blaze && distance(body.pos, e.pos) < KEEP_OFF))
        })
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= rules.defend_radius)
        // >>> sight (issue 76): judged after the radius, only the near.
        .filter(|(_, id, _)| {
            w.entities
                .get(id)
                .is_some_and(|e| sight_or_reach(w, &body, e))
        })
        // <<< sight
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id, k)| (id, k));
    if near.is_some() {
        return near;
    }
    // A shooter farther off only with the health for it (issue 16: blazes).
    if w.player.health.is_some_and(|h| h < rules.engage_health) {
        return None;
    }
    w.entities
        .iter()
        .filter(|(id, e)| !e.dead && rules.ranged.contains(&e.kind) && !ignored.contains(id))
        // One whose feet are more than a strike's reach over the eye is no fight from the floor
        // (a blaze 18.9 over the eye and a skeleton 16.2 over it were each held as the foe while
        // a wither skeleton or a fall killed the bot: race 45337951964).
        .filter(|(_, e)| e.pos[1] - (body.pos[1] + physics::EYE_HEIGHT) <= STRIKE_REACH)
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= rules.ranged_radius)
        // >>> sight (issue 76): a shooter chosen at range only when seen.
        .filter(|(_, id, _)| crate::seen::entity_id_seen(w, *id))
        // <<< sight
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id, k)| (id, k))
}

// >>> 76 (sprint wall L2)
/// The nearest live never-fight kind (a creeper) within `flee_radius` of `pos`, with its distance.
pub fn creeper_within(
    w: &World,
    rules: &SurvivalRules,
    pos: [f64; 3],
) -> Option<(i32, EntityKind, f64)> {
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && rules.never_fight.contains(&e.kind))
        .map(|(id, e)| (*id, e.kind, distance(pos, e.pos)))
        .filter(|(_, _, d)| *d <= rules.flee_radius)
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
}
// <<< 76

/// Server ticks a hit keeps its dealer the pressing foe: two swings of a wither skeleton.
pub const PRESSING_TICKS: u64 = 40;

/// The foe a running defend should turn to while its own is farther than `defend_radius`: the
/// nearest live hostile within `defend_radius` (a neutral kind only once provoked), else the
/// nearest mob within `ranged_radius` of a kind that hit the bot in the last `PRESSING_TICKS`.
/// Three bots died inside a defend held on a blaze or a skeleton out of reach while a wither
/// skeleton struck them (race 45337951964); with no such defend in hand one was killed in four
/// swings, unhurt.
pub fn pressing(w: &World, rules: &SurvivalRules, current: i32) -> Option<(i32, EntityKind)> {
    let body = w.body?;
    let now = w.session.server_ticks;
    // Never a shooter: two blazes, each "the kind that just hit", were turned to in turn six
    // times a tick and the fight never swung (race 45343420833 lane 0: 0 swings, dead at 600).
    let near = |radius: f64, want: &dyn Fn(&world::Entity) -> bool| {
        w.entities
            .iter()
            .filter(|(id, e)| {
                **id != current
                    && !e.dead
                    && hostile(e.kind)
                    && !NEVER_FOE.contains(&e.kind)
                    && !rules.ranged.contains(&e.kind)
                    && !rules.never_fight.contains(&e.kind)
                    && !crate::barter::calm_with_gold(w, e) // barter (82): never a calm piglin in gold
                    && want(e)
            })
            .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
            .filter(|(d, _, _)| *d <= radius)
            // >>> sight (issue 76): judged after the radius, only the near.
            .filter(|(_, id, _)| {
                w.entities
                    .get(id)
                    .is_some_and(|e| sight_or_reach(w, &body, e))
            })
            // <<< sight
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id, k)| (id, k))
    };
    near(rules.defend_radius, &|e| {
        !rules.neutral.contains(&e.kind) || provoked(w, e.kind)
    })
    .or_else(|| {
        near(rules.ranged_radius, &|e| {
            w.hits
                .iter()
                .any(|h| h.cause == Some(e.kind) && h.at_tick + PRESSING_TICKS >= now)
        })
    })
}

// >>> under fire (#168, #175; docs/problems/under-fire.md)
/// Server ticks an arrow keeps the bot under fire. Wide race 47626280828's skeleton deaths took
/// their arrows 40 to 120 ticks apart (a skeleton draws for 20 ticks on hard, 40 otherwise, and
/// misses some), so 200 holds through two misses; it is the iron search's own `hold_clear`.
pub const UNDER_FIRE_TICKS: u64 = 200;

/// The kinds that shoot arrows from a bow (the jar: `AbstractSkeleton`'s `RangedBowAttackGoal`).
pub const BOW_SHOOTERS: &[EntityKind] =
    &[EntityKind::Skeleton, EntityKind::Stray, EntityKind::Bogged];

/// Under fire: an arrow from a bow shooter of a `ranged` kind hit the bot within
/// `UNDER_FIRE_TICKS`, and a live one of those kinds within `ranged_radius` has a line to the
/// body past full blocks (`cover::seen_body_thin`: the arrow landed, so a partial block on the
/// line did not stop it). The nearest such shooter, with its distance.
///
/// `foe_except` leaves a shooter past `defend_radius` alone under `engage_health` (a blaze's
/// rule), and an ignored one (no way to it) at any health; neither had any other answer, so in
/// wide race 47626280828 16 bots were shot dead while they smelted, crafted, cut stairs or ate,
/// 4 to 14 arrows each (rs-l07-b00: 16 to 0 health in 180 ticks from one skeleton 6 to 9 off).
/// The answer is the retreat to cover (`Defend::under_fire`), never a walk at it.
pub fn under_fire(w: &World, rules: &SurvivalRules) -> Option<(i32, EntityKind, f64)> {
    let body = w.body?;
    let now = w.session.server_ticks;
    let bow = |k: EntityKind| BOW_SHOOTERS.contains(&k) && rules.ranged.contains(&k);
    let recent = |h: &&world::Hit| h.at_tick.saturating_add(UNDER_FIRE_TICKS) >= now;
    let shot = w
        .hits
        .iter()
        .filter(recent)
        .any(|h| h.cause.is_some_and(bow));
    // >>> fortress-search wall 29 (#302): a piglin's crossbow bolt is an arrow too. Race
    // 48378750778 (#302's prewall case on main): a bot cutting a search tunnel was hit by piglin
    // arrows ten times from 16.3 health to 1.0 in 300 ticks, 6 to 8 blocks off, and never
    // defended: `BOW_SHOOTERS` had no piglin. Only an arrow counts (a piglin with a sword hits
    // in melee, and the melee rows answer that).
    let bolt = w
        .hits
        .iter()
        .filter(recent)
        .any(|h| h.cause == Some(EntityKind::Piglin) && h.damage_type == "arrow");
    let shooter = |k: EntityKind| bow(k) || (bolt && k == EntityKind::Piglin);
    // <<< wall 29
    if !shot && !bolt {
        return None;
    }
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && shooter(e.kind))
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind, e.pos))
        .filter(|(d, ..)| *d <= rules.ranged_radius)
        .filter(|(.., p)| {
            crate::cover::seen_body_thin(w, &[crate::cover::shooter_eye(*p)], body.pos)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(d, id, k, _)| (id, k, d))
}

/// Whether the shooter `under_fire` named is one the plain check does not see: its line passes
/// a partial block (#168, the shielded bot's wall). For the ledger's count.
pub fn past_a_thin_block(w: &World, foe: i32) -> bool {
    let (Some(body), Some(e)) = (w.body, w.entities.get(&foe)) else {
        return false;
    };
    !crate::cover::seen_body(w, &[crate::cover::shooter_eye(e.pos)], body.pos)
}
/// Arrows land and `under_fire` names no shooter (#168, the shielded bot's wall: rs-l06-b11 of
/// race 48968079296 stood at its furnace in a collect and eat loop to its death, 6 arrows
/// landed, no defend begun): what each live bow shooter within twice `ranged_radius` is to the
/// check, for the ledger. `None` when no arrow hit within `UNDER_FIRE_TICKS` or a shooter is
/// named.
pub fn fire_unanswered(w: &World, rules: &SurvivalRules) -> Option<String> {
    let body = w.body?;
    let now = w.session.server_ticks;
    let arrows = w
        .hits
        .iter()
        .filter(|h| h.at_tick.saturating_add(UNDER_FIRE_TICKS) >= now)
        .filter(|h| h.damage_type == "arrow" || h.cause.is_some_and(|k| BOW_SHOOTERS.contains(&k)))
        .count();
    if arrows == 0 || under_fire(w, rules).is_some() {
        return None;
    }
    let causes: Vec<String> = w
        .hits
        .iter()
        .filter(|h| h.at_tick.saturating_add(UNDER_FIRE_TICKS) >= now)
        .map(|h| format!("{} by {:?} at {}", h.damage_type, h.cause, h.at_tick))
        .collect();
    let mut shooters: Vec<(f64, String)> = w
        .entities
        .iter()
        .filter(|(_, e)| !e.dead && BOW_SHOOTERS.contains(&e.kind))
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e))
        .filter(|(d, ..)| *d <= rules.ranged_radius * 2.0)
        .map(|(d, id, e)| {
            let eye = crate::cover::shooter_eye(e.pos);
            let seen = crate::cover::seen_body(w, &[eye], body.pos);
            let thin = crate::cover::seen_body_thin(w, &[eye], body.pos);
            // The first cell with a block on the line from its eye to the bot's eye.
            let aim = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
            let stop = crate::scoop::ray_cells(eye, aim)
                .into_iter()
                .find(|c| {
                    w.block_at(world::BlockPos::new(c.0, c.1, c.2))
                        .and_then(data::generated::shapes::collision)
                        != Some(data::types::Collision::Empty)
                })
                .map(|c| (c, w.block_at(world::BlockPos::new(c.0, c.1, c.2))));
            (
                d,
                format!(
                    "{:?} {id} {d:.1} off, {:.1} over the feet, a ranged kind: {}, in range {}: {}, \
                     seen by the check: {seen}, past partial blocks: {thin}, its line to the eye stops \
                     at {stop:?}",
                    e.kind,
                    e.pos[1] - body.pos[1],
                    rules.ranged.contains(&e.kind),
                    rules.ranged_radius,
                    d <= rules.ranged_radius
                ),
            )
        })
        .collect();
    shooters.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(format!(
        "{arrows} arrow hits within {UNDER_FIRE_TICKS} ticks ({}); health {:?}; bow shooters known: {}",
        causes.join(", "),
        w.player.health,
        if shooters.is_empty() {
            "none".to_owned()
        } else {
            shooters
                .into_iter()
                .map(|(_, s)| s)
                .collect::<Vec<_>>()
                .join("; ")
        }
    ))
}
// <<< under fire

// >>> strafe (70): wall L4 (docs/problems/strafe.md). Race 46214395151 rs-l02-b03: a creeper
// retreat at 7.5 switched to a pressing zombie, with creepers at 7 and 8, fought, and was blown up
// at 7860. The nearest live never-fought foe within `flee_radius`, and its distance: while one
// stands there, a running defend never turns to a pressing foe.
pub fn never_fight_near(w: &World, rules: &SurvivalRules) -> Option<(i32, f64)> {
    let body = w.body?;
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && rules.never_fight.contains(&e.kind))
        .map(|(id, e)| (*id, distance(body.pos, e.pos)))
        .filter(|(_, d)| *d <= rules.flee_radius)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
}
// <<< strafe (70)

/// A fireball whose line passes this near the body's middle is stepped out of: clojurecraft
/// measured 212 small fireballs, and every one of the 24 that hit passed within 1.4 blocks; none
/// of 76 passing 1.5 or more away did (brain/oracle/architecture/cc-blaze-hunt.md).
pub const DODGE_CLEAR: f64 = 1.5;
/// Ticks a dodge walks: 8 at a walk are 1.7 blocks. A fireball arrives 6 to 15 ticks after it
/// appears.
pub const DODGE_TICKS: u64 = 8;
/// Fireballs farther than this are not looked at.
pub const DODGE_RANGE: f64 = 30.0;

// >>> 76 (bow-mobs wall 3: a ghast's fireball dodged by defend too)
/// A ghast's fireball (`minecraft:fireball`, `LargeFireball`) bursts where it lands, and its blast
/// hurts out to twice its power: the 26.1.2 jar, `Ghast$GhastShootFireballGoal` passes
/// `Ghast.getExplosionPower()` (1 unless the NBT says otherwise) to `LargeFireball`, whose
/// `onHit` calls `Level.explode` with it; `ServerExplosion.hurtEntities` takes `radius × 2` as
/// its reach (as `sim::end` models the crystal's). So a line within 2 of the body is stepped out
/// of, not the small fireball's measured 1.5. The reach is to the feet from the burst; the line
/// is judged against the middle, so this is the reach, not a margin over it.
pub const LARGE_FIREBALL_CLEAR: f64 = 2.0;

/// The clearance a fireball of this kind is stepped out of within.
pub fn clear_of(kind: EntityKind) -> f64 {
    if kind == EntityKind::Fireball {
        LARGE_FIREBALL_CLEAR
    } else {
        DODGE_CLEAR
    }
}

/// A fireball whose line passes within its kind's clearance of the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InLine {
    pub id: i32,
    pub kind: EntityKind,
    /// From the ball to the body's middle.
    pub far: f64,
    /// The way to step out of its line (`dodge_side`).
    pub side: [f64; 2],
    /// The server had sent its velocity (or the spawn's): not taken to fly at the body.
    pub known: bool,
}

/// The nearest live fireball (a ghast's `fireball` or a blaze's `small_fireball`) within
/// `DODGE_RANGE` of the body's middle `mid` whose line passes within `clear_of` its kind, not in
/// `skip`: the one finder both defend's dodge and the volley's bar use. Its line is judged on the
/// velocity heard, else the spawn's; one with neither, or a still one, is taken to fly at `mid`.
pub fn fireball_in_line(w: &World, mid: [f64; 3], skip: &[i32]) -> Option<InLine> {
    w.entities
        .iter()
        .filter(|(id, e)| {
            !e.dead
                && matches!(e.kind, EntityKind::Fireball | EntityKind::SmallFireball)
                && !skip.contains(id)
        })
        .map(|(id, e)| (distance(e.pos, mid), *id, e))
        .filter(|(d, _, _)| *d <= DODGE_RANGE)
        .filter_map(|(far, id, e)| {
            let v = e.velocity.or(e.spawn_velocity);
            dodge_side_within(mid, e.pos, v, clear_of(e.kind)).map(|side| InLine {
                id,
                kind: e.kind,
                far,
                side,
                known: v.is_some(),
            })
        })
        .min_by(|a, b| a.far.total_cmp(&b.far).then(a.id.cmp(&b.id)))
}
// <<< 76

/// The way to step out of a fireball's line, on the plane (a unit vector), or `None` when it
/// will pass `DODGE_CLEAR` or more from `mid` or is flying away. `velocity` unknown (the server
/// has sent none yet): it is taken to fly straight at `mid`. A line through the body is left to
/// the left of its heading.
pub fn dodge_side(mid: [f64; 3], ball: [f64; 3], velocity: Option<[f64; 3]>) -> Option<[f64; 2]> {
    dodge_side_within(mid, ball, velocity, DODGE_CLEAR)
}

/// `dodge_side` with the clearance given (`clear_of` the ball's kind).
pub fn dodge_side_within(
    mid: [f64; 3],
    ball: [f64; 3],
    velocity: Option<[f64; 3]>,
    clear: f64,
) -> Option<[f64; 2]> {
    let rel = [mid[0] - ball[0], mid[1] - ball[1], mid[2] - ball[2]];
    let v = velocity
        .filter(|v| (v[0] * v[0] + v[2] * v[2]).sqrt() > 0.05)
        .unwrap_or(rel);
    let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if vv < 1e-9 {
        return None;
    }
    let t = (rel[0] * v[0] + rel[1] * v[1] + rel[2] * v[2]) / vv;
    if t < 0.0 {
        return None;
    }
    let off = [rel[0] - v[0] * t, rel[1] - v[1] * t, rel[2] - v[2] * t];
    if (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() >= clear {
        return None;
    }
    let flat = (off[0] * off[0] + off[2] * off[2]).sqrt();
    if flat > 0.2 {
        return Some([off[0] / flat, off[2] / flat]);
    }
    let h = (v[0] * v[0] + v[2] * v[2]).sqrt();
    (h > 1e-9).then(|| [v[2] / h, -v[0] / h])
}

/// A jump leaves the ground for about 12 ticks and falls from the seventh: the jump goes this
/// many ticks before the swing is ready, and a ready swing waits at most `CRIT_WAIT` for the fall.
pub const CRIT_LEAD: u64 = 7;
pub const CRIT_WAIT: u32 = 8;

/// Ticks a shooter's fight stands with its foe out of reach and no step to take toward it (a
/// floor missing, fire or lava ahead, or the foe over the reach) before it is answered from
/// cover: a second.
pub const NO_WAY_TICKS: u32 = 20;

/// Server ticks a hit from a neutral kind keeps it a foe: vanilla's anger lasts 20 to 39 seconds
/// (`ZombifiedPiglin`'s persistent anger); the shortest, 400 ticks.
pub const PROVOKED_TICKS: u64 = 400;

/// Whether one of `kind` has hit the bot within `PROVOKED_TICKS`.
pub fn provoked(w: &World, kind: EntityKind) -> bool {
    let now = w.session.server_ticks;
    w.hits
        .iter()
        .any(|h| h.cause == Some(kind) && h.at_tick + PROVOKED_TICKS >= now)
}

/// Under the danger line: health the next two hits and a margin would take (data).
pub fn in_danger(w: &World, rules: &SurvivalRules) -> bool {
    w.player.health.is_some_and(|h| h <= rules.danger_health)
}

fn mob_health(w: &World, id: i32) -> Option<f32> {
    w.entities.get(&id).and_then(world::Entity::health)
}

/// The health at or under which a shooter's fight turns to a retreat to cover: `shooter_retreat_health`
/// while a rest can heal (safe food held, or the food bar at 18 or more: `crate::can_heal`), else
/// the danger line. A retreat is the way to a rest, and the spawner task takes no rest that cannot
/// heal (spawner wall 7): at 9 to 13 health with nothing to eat the fight and the cover would hand
/// the bot back and forth with nothing coming back.
pub fn retreat_line(w: &World, rules: &SurvivalRules) -> f32 {
    if crate::can_heal(w.player.food, crate::eat::best_food(w, rules).is_some()) {
        rules.shooter_retreat_health
    } else {
        rules.danger_health
    }
}

/// The stance a foe of `kind` is met with: a retreat from a `never_fight` kind, under the danger
/// line, and from a shooter at or under its own line (a fight begun at 9.9 with two blazes in
/// touch ended in 20 ticks: blaze-fight wall 4).
// >>> 75i
/// The health the fight's lines read: the health, less `burn` while the bot is alight (footwork
/// on). A bot hit by a fireball and burning at 9 is a bot at 4 that has not yet felt it.
pub fn felt_health(w: &World) -> Option<f32> {
    let h = w.player.health?;
    let owed = crate::footwork::FootRules::compiled()
        .ok()
        .filter(|fr| fr.enabled && w.player.on_fire)
        .map_or(0.0, |fr| fr.burn);
    #[allow(clippy::cast_possible_truncation)]
    Some(h - owed as f32)
}

/// Whether the burn alone puts the felt health at or under the danger line (the plain one,
/// or a shooter's retreat line for `shooter`): the health itself is over it.
pub fn burn_danger(w: &World, rules: &SurvivalRules, shooter: bool) -> bool {
    let line = if shooter {
        retreat_line(w, rules)
    } else {
        rules.danger_health
    };
    w.player.health.is_some_and(|h| h > line) && felt_health(w).is_some_and(|f| f <= line)
}
// <<< 75i

// >>> #168 (docs/problems/trial-chamber.md): an active trial spawner near, by its own sign.
/// The trial alarm at the body now (`trial::alarm`), if any.
fn in_trial(w: &World) -> Option<crate::trial::Alarm> {
    let body = w.body?;
    crate::trial::alarm(w, body.pos, w.session.server_ticks)
}
// <<< #168

/// The stance for a lone archer at hand (`close_in::at_hand`): `stance_for` without the
/// shooter's own retreat line, which is what the rule sets aside; every other retreat stays.
pub fn at_hand_stance(w: &World, kind: EntityKind, rules: &SurvivalRules) -> Stance {
    let swarmed = crate::footwork::FootRules::compiled()
        .ok()
        .and_then(|fr| crate::footwork::swarm(w, &fr))
        .is_some();
    if rules.never_fight.contains(&kind)
        || in_danger(w, rules)
        || swarmed
        || burn_danger(w, rules, false)
        || in_trial(w).is_some()
    {
        Stance::Retreat
    } else {
        Stance::Fight
    }
}

fn stance_for(w: &World, kind: EntityKind, rules: &SurvivalRules) -> Stance {
    let hurt = rules.ranged.contains(&kind)
        && w.player.health.is_some_and(|h| h <= retreat_line(w, rules));
    // footwork (75): a melee swarm is never fought (`footwork::swarm`).
    let swarmed = crate::footwork::FootRules::compiled()
        .ok()
        .and_then(|fr| crate::footwork::swarm(w, &fr))
        .is_some();
    if rules.never_fight.contains(&kind)
        || in_danger(w, rules)
        || hurt
        || swarmed
        || burn_danger(w, rules, rules.ranged.contains(&kind))
        || (rules.ranged.contains(&kind) && in_trial(w).is_some())
    // #168
    {
        Stance::Retreat
    } else {
        Stance::Fight
    }
}

/// A small foe this near is in the shaft with the bot: a cell's half diagonal (0.71) and its own
/// half width (0.2), rounded up to a block.
const HOLD_BROKEN_WITHIN: f64 = 1.0;

impl Defend {
    /// fx-late (blaze defend): the foe is a live blaze in touch: within `KEEP_OFF`, or within
    /// `KEEP_OFF + TOUCH_HOLD` once struck in touch in this defend or after a blaze's blow within
    /// `BLOW_TICKS`.
    fn blaze_touch(&self, w: &World, feet: [f64; 3]) -> bool {
        let Some(d) = w
            .entities
            .get(&self.foe)
            .filter(|e| !e.dead && e.kind == EntityKind::Blaze)
            .map(|e| distance(feet, e.pos))
        else {
            return false;
        };
        let now = w.session.server_ticks;
        let blow = w.hits.iter().any(|h| {
            h.damage_type == "mob_attack"
                && h.cause == Some(EntityKind::Blaze)
                && h.at_tick + BLOW_TICKS >= now
        });
        d < KEEP_OFF || (d < KEEP_OFF + TOUCH_HOLD && (self.touch_after_rods || blow))
    }

    /// A retreat's strike at a melee foe within reach, when a swing is ready: the weapon to the
    /// hand first, then the attack, the feet still backing away. Counted as the fight's swings
    /// are, so the defend's ledger line shows a retreat that struck.
    fn retreat_strike(
        &mut self,
        w: &World,
        body: &physics::Body,
        target: [f64; 3],
        tick: u64,
    ) -> Option<Act> {
        let health = mob_health(w, self.foe);
        if health
            .zip(self.last_health)
            .is_some_and(|(now, was)| now < was)
        {
            self.last_hit_at = tick;
            self.landed += 1;
        }
        self.last_health = health.or(self.last_health);
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        if distance(eye, target) > STRIKE_REACH {
            return None;
        }
        if let Some(wp) = crate::hunt::weapon(w) {
            match hold::toward(w, wp) {
                Hold::Held | Hold::Missing => {}
                Hold::Act(a) => return Some(a),
                Hold::Wait => return None,
            }
        }
        let ready = (crate::hunt::swing_ticks(w) * crate::dig::slowdown(w)).ceil() as u64 + 1;
        if self
            .last_swing
            .is_some_and(|t| tick.saturating_sub(t) < ready)
        {
            return None;
        }
        self.last_swing = Some(tick);
        self.swings += 1;
        Some(Act::Attack { entity: self.foe })
    }

    pub fn new(w: &World, foe: i32, kind: EntityKind, rules: &SurvivalRules, tick: u64) -> Self {
        let mut d = Self::begun(w, foe, kind, rules, tick);
        // 75i: a fight not begun while the burn puts the bot under its line, noted.
        if burn_danger(w, rules, rules.ranged.contains(&kind)) {
            d.burn_noted = true;
            d.notes.push(format!(
                "footwork: burning at health {:?}: it counts as {:?}; {kind:?} {foe} not fought",
                w.player.health,
                felt_health(w)
            ));
        }
        d
    }

    // >>> under fire (#168, #175)
    /// A defend on a shooter `under_fire` found: a retreat to cover from the start, whatever the
    /// health, its note the first of the fight's.
    pub fn under_fire(
        w: &World,
        (foe, kind, d): (i32, EntityKind, f64),
        rules: &SurvivalRules,
        tick: u64,
    ) -> Self {
        let mut f = Self::new(w, foe, kind, rules, tick);
        f.stance = Stance::Retreat;
        f.fired_on = true;
        f.notes.push(format!(
            "under fire: {kind:?} {foe} at {d:.1} sees the bot, an arrow within {UNDER_FIRE_TICKS} \
             ticks; health {:?}: to cover",
            w.player.health
        ));
        f
    }
    // <<< under fire

    /// A defend on the nearest of a group of archers with a line (`close_in::group`): a retreat
    /// out of their sight from the start, whatever the health, before any arrow; no wall.
    pub fn from_group(
        w: &World,
        (foe, kind, d, n): (i32, EntityKind, f64, usize),
        rules: &SurvivalRules,
        tick: u64,
    ) -> Self {
        let mut f = Self::new(w, foe, kind, rules, tick);
        f.stance = Stance::Retreat;
        f.notes.push(format!(
            "a group of archers: {n} with a line, the nearest {kind:?} {foe} at {d:.1}; health {:?}: \
             out of their sight",
            w.player.health
        ));
        f
    }

    fn begun(w: &World, foe: i32, kind: EntityKind, rules: &SurvivalRules, tick: u64) -> Self {
        let stance = stance_for(w, kind, rules);
        Self {
            foe,
            kind,
            stance,
            last_seen: w.entities.get(&foe).map_or([0.0; 3], |e| e.pos),
            faced_at: None,
            last_swing: None,
            swings: 0,
            landed: 0,
            health_start: w.player.health,
            max_dy: f64::NEG_INFINITY,
            charged_ticks: 0,
            last_health: None,
            last_hit_at: tick,
            started: tick,
            flee: None,
            fled_at: None,
            held_back: 0,
            // >>> E2
            away_steps: 0,
            // <<< E2
            cover: None,
            covered_at: None,
            cover_tried: Vec::new(),
            kept_off: 0,
            closing: false,
            fired_on: false,
            wall_blocks: 0,
            wall_at: 0,
            wall_closed: false,
            close_walk: None,
            close_routes: 0,
            close_routed_at: None,
            dodging: None,
            dodged: Vec::new(),
            post: None,
            posted_at: None,
            spawner: None,
            walking_post: false,
            post_refused: 0,
            passing_swings: 0,
            rod_steps: 0,
            fire_steps: 0,
            edge_sneak_ticks: 0,
            fire_held: 0,
            given_up: false,
            crit_wait: 0,
            falling_swings: 0,
            // >>> crit (74)
            foe_swing_at: None,
            foe_marks: (None, None, None),
            // <<< crit (74)
            dodges: 0,
            dodges_known: 0,
            no_way: 0,
            held_note_at: None,
            touch_after_rods: false,
            touch_strikes: 0,
            sweeps_held: 0,
            // >>> strafe (70)
            route_held: 0,
            way_out: Default::default(),
            held_for: None,
            kept_for: None,
            stall: None,
            // <<< strafe (70)
            standoff: None, // #178
            standoff_left: None,
            standoff_low: 0.0,
            standoff_foe: [0.0; 3],
            standoff_foe_moved: false,
            standoff_at: None,
            // >>> footwork (75)
            side: crate::footwork::Side::default(),
            foot: None,
            foot_counts: FootCounts::default(),
            foot_climb: false,
            guard_yaw: None,
            dig_in: None,
            dig_in_failed: false,
            dug_in_ticks: 0,
            swarm_noted: false,
            let_come: 0,
            crowd_noted: false,
            blaze_clock: crate::footwork::BlazeClock::default(), // 75e
            blaze_touch_read: (None, false),                     // 75e
            touch_stays: 0,                                      // 75e
            touch_stay_ticks: 0,                                 // 75e
            touch_staying: false,                                // 75e
            burn_noted: false,                                   // 75i
            // <<< footwork (75)
            notes: Vec::new(),
            // >>> 76
            by_bow: false,
            creeper_ranks: 0,
            trial_from: None, // #168
            trial_turns: 0,   // #168
            large_dodges: 0,
            // <<< 76
        }
    }

    /// A retreat from a shooter (blaze-fight wall 3): done where none of them sees the bot, else
    /// along a route to the nearest cell none sees. `None` when there is no such cell or no way
    /// to one (the retreat then backs away as from any foe), and while the foe is within
    /// `defend_radius` with the bot unseen.
    fn cover_step(
        &mut self,
        w: &World,
        body: &physics::Body,
        near: bool,
        wall_max: u32,
        tick: u64,
    ) -> Option<(Controls, Option<Act>, DefendStatus)> {
        let still = Controls::default();
        let eyes = crate::cover::shooters(w);
        let feet = crate::path::feet_cell(body.pos);
        // Under fire (#168): cover is behind full blocks, as the check that began this defend
        // read the line (`under_fire`); else it ends "in cover" where the arrows land.
        let thin = self.fired_on;
        let seen = if thin {
            crate::cover::seen_body_thin(w, &eyes, body.pos)
        } else {
            crate::cover::seen_body(w, &eyes, body.pos)
        };
        if !seen && self.wall_blocks > 0 && !self.wall_closed {
            self.wall_closed = true;
            self.notes.push(format!(
                "line closed against {:?} {} after {} blocks at {feet:?}",
                self.kind, self.foe, self.wall_blocks
            ));
        }
        if !seen {
            if near {
                return None;
            }
            self.notes.push(format!(
                "in cover at {feet:?}: none of {} shooters sees the bot",
                eyes.len()
            ));
            return Some((still, None, DefendStatus::Done));
        }
        // Under fire, cover is made where the bot stands before any is walked to (wall 9): a held
        // block into the cell the shooter's line comes in through, one a look, the next line's
        // after it. With no block held, nothing to click or the count spent, the walk as before.
        if self.fired_on && body.on_ground && self.wall_blocks < wall_max {
            if tick < self.wall_at {
                return Some((still, None, DefendStatus::Running));
            }
            let item = crate::SHELTER_BLOCKS
                .iter()
                .copied()
                .find(|k| crate::craft::count(w, *k) > 0);
            let block = crate::cover::wall_block(w, &eyes, body.pos, thin);
            if let Some((item, (cell, click, face))) = item.zip(block)
                && w.window.is_none()
                && w.click.is_none()
            {
                match crate::hold::toward(w, item) {
                    crate::hold::Hold::Held => {
                        self.wall_at = tick + crate::SHELTER_EVERY_TICKS;
                        self.wall_blocks += 1;
                        self.wall_closed = false;
                        self.cover = None;
                        self.notes.push(format!(
                            "wall placed against {:?} {}: block {} at {cell:?} on {click:?} face {face}, feet {feet:?}, {} shooters see the bot",
                            self.kind,
                            self.foe,
                            self.wall_blocks,
                            eyes.len()
                        ));
                        let act = Act::UseOn {
                            pos: world::BlockPos::new(click.0, click.1, click.2),
                            face,
                        };
                        return Some((still, Some(act), DefendStatus::Running));
                    }
                    crate::hold::Hold::Act(a) => {
                        return Some((still, Some(a), DefendStatus::Running));
                    }
                    crate::hold::Hold::Wait => {
                        return Some((still, None, DefendStatus::Running));
                    }
                    crate::hold::Hold::Missing => {}
                }
            }
        }
        if self.cover.is_none()
            && self
                .covered_at
                .is_none_or(|t| tick.saturating_sub(t) >= FLEE_RETRY_TICKS)
        {
            self.covered_at = Some(tick);
            // A cell walked to and still seen from (a wall's top the body slides off, a blaze
            // that moved) is not walked to again: one bot walked to (127, 62, 165) eleven times
            // in 220 ticks and burned there (race 45338756013 lane 2).
            let cells = if thin {
                crate::cover::cover_cells_thin(w, &eyes)
            } else {
                crate::cover::cover_cells(w, &eyes)
            };
            for c in cells
                .into_iter()
                .filter(|c| !self.cover_tried.contains(c) && !edge(w, *c))
                .take(COVER_TRIES)
            {
                let mut walk = crate::walk::Walk::new(
                    c,
                    crate::path::Goal::Block { pos: c },
                    crate::walk::Arrive::Goal,
                    tick,
                );
                if walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found) {
                    self.notes.push(format!(
                        "retreat to cover at {c:?} from {feet:?}: {} shooters see the bot",
                        eyes.len()
                    ));
                    self.cover = Some(walk);
                    break;
                }
            }
        }
        let walk = self.cover.as_mut()?;
        let (c, status) = walk.step(w, tick);
        if status != crate::walk::TaskStatus::Running {
            // There, or the walk failed: the next tick looks again, for another cell.
            self.cover_tried.push(walk.target);
            self.cover = None;
        }
        Some((c, None, DefendStatus::Running))
    }

    // >>> close in (#168)
    /// A route in to an archer the straight close-in cannot step toward (`close_in::route`),
    /// searched at most every `FLEE_RETRY_TICKS`, dropped when the archer has moved 3 blocks
    /// from its end. `None` with no route: the fight counts no way as before.
    fn close_route(
        &mut self,
        w: &World,
        pos: [f64; 3],
        over_eye: f64,
        d: f64,
        tick: u64,
    ) -> Option<(Controls, Option<Act>, DefendStatus)> {
        let foe = crate::path::feet_cell(pos);
        let moved = |walk: &crate::walk::Walk| {
            let (x, y, z) = walk.target;
            distance(
                [f64::from(x), f64::from(y), f64::from(z)],
                [f64::from(foe.0), f64::from(foe.1), f64::from(foe.2)],
            ) > 3.0
        };
        if self.close_walk.as_ref().is_some_and(moved) {
            self.close_walk = None;
        }
        if self.close_walk.is_none()
            && self
                .close_routed_at
                .is_none_or(|t| tick.saturating_sub(t) >= FLEE_RETRY_TICKS)
        {
            self.close_routed_at = Some(tick);
            if let Some(walk) = crate::close_in::route(w, foe, tick) {
                self.close_routes += 1;
                self.notes.push(format!(
                    "close in on {:?} {} by a route: {} steps, {d:.1} off, {over_eye:.1} over the eye; health {:?}",
                    self.kind,
                    self.foe,
                    walk.waypoints.as_ref().map_or(0, Vec::len),
                    w.player.health
                ));
                self.close_walk = Some(walk);
            }
        }
        let walk = self.close_walk.as_mut()?;
        let (c, status) = walk.step(w, tick);
        if status != crate::walk::TaskStatus::Running {
            self.close_walk = None;
        }
        self.no_way = 0;
        Some((c, None, DefendStatus::Running))
    }
    // <<< close in

    /// The nearest live mob of the foe's kind within `KEEP_OFF` of the feet: one in touch.
    fn in_touch(&self, w: &World, feet: [f64; 3]) -> Option<[f64; 3]> {
        w.entities
            .values()
            .filter(|e| !e.dead && e.kind == self.kind)
            .map(|e| (distance(feet, e.pos), e.pos))
            .filter(|(d, _)| *d < KEEP_OFF)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }

    /// The live mob of the foe's kind nearest the eye by its box, within `STRIKE_REACH` and in
    /// plain sight: the one a shooter's fight strikes, whichever it set out for (blaze-fight
    /// wall 2).
    fn in_reach(&self, w: &World, eye: [f64; 3]) -> Option<i32> {
        w.entities
            .iter()
            .filter(|(_, e)| !e.dead && e.kind == self.kind)
            .map(|(id, e)| (box_distance(eye, e.pos), *id, e.pos))
            .filter(|(d, _, pos)| *d <= STRIKE_REACH && sight(w, eye, middle(*pos)))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id, _)| id)
    }

    /// The yaw to walk this tick to step out of a fireball's line (blaze-fight wall 7): a dodge
    /// begun holds `DODGE_TICKS`; each fireball starts one dodge. The side is the one its line
    /// leaves the body on, or the other when no safe step lies that way.
    fn dodge(&mut self, w: &World, body: &physics::Body, tick: u64) -> Option<f64> {
        if let Some((until, yaw)) = self.dodging {
            if tick < until {
                return safe_step(w, body.pos, yaw).then_some(yaw);
            }
            self.dodging = None;
        }
        // Issue 76: a ghast's fireball too, through the finder the volley uses (it was the small
        // fireball alone, on the heard velocity alone).
        let ball = fireball_in_line(w, middle(body.pos), &self.dodged)?;
        self.dodges_known += u32::from(ball.known);
        self.dodged.push(ball.id);
        if self.dodged.len() > 64 {
            self.dodged.remove(0);
        }
        let side = ball.side;
        let yaw_of = |s: [f64; 2]| (-s[0]).atan2(s[1]).to_degrees().rem_euclid(360.0);
        let yaw = [side, [-side[0], -side[1]]]
            .into_iter()
            .map(yaw_of)
            .find(|y| safe_step(w, body.pos, *y))?;
        self.dodging = Some((tick + DODGE_TICKS, yaw));
        self.dodges += 1;
        // >>> 76: a ghast's fireball dodged is counted and noted apart from a blaze's.
        if ball.kind == EntityKind::Fireball {
            self.large_dodges += 1;
            self.notes.push(format!(
                "dodge ghast fireball {}: {:.1} off, its line within {LARGE_FIREBALL_CLEAR} of the body, fighting {:?} {}; {DODGE_TICKS} ticks along yaw {yaw:.0}; {} ghast-fireball dodges of {}",
                ball.id, ball.far, self.kind, self.foe, self.large_dodges, self.dodges
            ));
        }
        // <<< 76
        Some(yaw)
    }

    /// #178 (docs/problems/creeper-standoff.md): a retreat from a never-fought foe (a creeper)
    /// whose distance from it never grows `retreat_stall_gain` past its mark in
    /// `standoff_ticks` ends. Motion is not progress: in a dead end with an idle creeper 8 to 10
    /// off, race 47626280828 rs-l06-b09 "retreated" into the wall 7,540 ticks until the creeper
    /// came round; in race 47689762507 rs-l00-b04 shuttled between two spots 5 apart for 10,000
    /// ticks. Inside `standoff_min` (a creeper's blast reach) only a foe that never moved in the
    /// window is left, never inside `fuse_range` plus the gain: race 47706391904 rs-l00-b09
    /// backed off 23,800 ticks from Creeper 1592 standing still at 5.2, with no way to the bot.
    /// The nearest it came is kept: the planner then holds the foe while it stays past that,
    /// less the gain, and, for a still one inside the blast reach, while it stays put
    /// (`Plan::standoff_holds`). Noted.
    fn standoff_ends(
        &mut self,
        rules: &SurvivalRules,
        body: &physics::Body,
        foe: [f64; 3],
        d: f64,
        tick: u64,
    ) -> bool {
        let now = StallMark {
            tick,
            d,
            feet: body.pos,
            health: None,
            landed: 0,
        };
        let mark = *self.standoff.get_or_insert(now);
        let gain = rules.retreat_stall_gain;
        let fresh = mark.tick == tick;
        // The foe on new near ground is coming on (it chases): the retreat is the answer. A
        // shuttle's lows repeat and never mark again (race 47695483525 left a creeper that
        // walked in from 16.1 to 7.8 before this).
        let advanced = !fresh && d < self.standoff_low - gain;
        if fresh || d > mark.d + gain || d < rules.fuse_range + gain || advanced {
            self.standoff = Some(now);
            self.standoff_low = d;
            self.standoff_foe = foe;
            self.standoff_foe_moved = false;
            return false;
        }
        self.standoff_low = self.standoff_low.min(d);
        self.standoff_foe_moved |= distance(foe, self.standoff_foe) > gain;
        let held = tick.saturating_sub(mark.tick);
        if held < rules.standoff_ticks {
            return false;
        }
        let low = self.standoff_low;
        // Inside the blast reach a foe that moved may yet find its way: the retreat goes on.
        if low < rules.standoff_min && self.standoff_foe_moved {
            self.standoff = Some(now);
            self.standoff_low = d;
            self.standoff_foe = foe;
            self.standoff_foe_moved = false;
            return false;
        }
        let still = low < rules.standoff_min;
        self.standoff_left = Some(low);
        self.standoff_at = still.then_some(foe);
        self.notes.push(format!(
            "standoff left: {:?} {} at {d:.1}, never past {:.1} in {held} ticks (nearest {low:.1}); \
             the foe held while it stays past {:.1}{}",
            self.kind,
            self.foe,
            mark.d + gain,
            standoff_line(rules, low),
            if still {
                " and stays put (still inside the blast reach)"
            } else {
                ""
            }
        ));
        true
    }

    /// A swing at a mob of the foe's kind in reach, when the weapon is in hand (or the step that
    /// brings it there) and a full swing is ready; no neutral mob in the sweep.
    // >>> footwork (75)
    /// Under the danger line or in a melee swarm, with a melee foe within `dig_in_within`: dig
    /// in (`dig_in`: a shaft, sealed over the head, or a pillar where no dig is safe), then hold
    /// there, eating when hungry. `None`: the retreat goes on as before (no such press, or the
    /// dig-in refused or failed: noted once).
    fn dig_in_step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
        toward: f64,
    ) -> Option<(Controls, Option<Act>, DefendStatus)> {
        let fr = crate::footwork::FootRules::compiled().ok()?;
        let s = &fr.swarm;
        if self.dig_in.is_none() {
            if self.dig_in_failed {
                return None;
            }
            let swarm = crate::footwork::swarm(w, &fr);
            let danger = in_danger(w, rules);
            let near = crate::footwork::melee_near(w, &fr, s.dig_in_within);
            if !(danger || swarm.is_some()) || near.is_empty() {
                return None;
            }
            // A small foe comes down the shaft too: sealed in with it, the bot only lost health
            // (docs/problems/end-kit-down.md wall 4, 19 health to 0).
            if let Some((d, id)) = crate::footwork::small_near(w, &fr, s.dig_in_within).first() {
                self.dig_in_failed = true;
                self.notes.push(format!(
                    "dig in refused: {:?} {id} at {d:.1} fits beside the body in a shaft",
                    w.entities.get(id).map(|e| e.kind)
                ));
                return None;
            }
            let body = w.body?;
            // Already in a shaft one wide (a dig-in of an earlier defend): held there, eating
            // when hungry; never dug deeper.
            if crate::dig_in::in_shaft(w) {
                self.notes.push(format!(
                    "held in a shaft{}: {} melee foes within {:.0}, health {:?}",
                    if crate::dig_in::sealed(w) {
                        ", sealed"
                    } else {
                        ""
                    },
                    near.len(),
                    s.dig_in_within,
                    w.player.health
                ));
                self.dig_in = Some(crate::dig_in::DigIn::held(w, tick));
            } else {
                match crate::dig_in::DigIn::new(
                    w,
                    tick,
                    s.dig_in_ticks,
                    s.dig_max_ticks,
                    s.depth,
                    s.lava_level,
                ) {
                    Ok(di) => {
                        self.notes.push(format!(
                            "dig in: {} melee foes within {:.0} ({} within {:.0}), health {:?}{}: {} under {:?}",
                            crate::footwork::melee_near(w, &fr, s.radius).len(),
                            s.radius,
                            near.len(),
                            s.dig_in_within,
                            w.player.health,
                            if danger { ", under the danger line" } else { "" },
                            match di.phase {
                                crate::dig_in::Phase::Pillar { .. } => "a pillar".to_owned(),
                                _ => format!("a shaft {} deep, then sealed", s.depth),
                            },
                            crate::path::feet_cell(body.pos)
                        ));
                        self.dig_in = Some(di);
                    }
                    Err(why) => {
                        self.dig_in_failed = true;
                        self.notes.push(format!("dig in refused: {why}"));
                        return None;
                    }
                }
            }
        }
        // The hold's progress invariant: a foe in the shaft with the bot ends it, struck there
        // when health allows (`retreat_strike`).
        if let Some((d, id)) = crate::footwork::small_near(w, &fr, HOLD_BROKEN_WITHIN).first() {
            self.dig_in = None;
            self.dig_in_failed = true;
            self.notes.push(format!(
                "dig in broken: {:?} {id} at {d:.1} is in the shaft, health {:?}",
                w.entities.get(id).map(|e| e.kind),
                w.player.health
            ));
            return None;
        }
        let food = crate::eat::best_food(w, rules);
        let di = self.dig_in.as_mut()?;
        let status = di.step(w, tick, s.depth, s.dig_max_ticks, food);
        self.notes.append(&mut di.notes);
        match status {
            crate::dig_in::Status::Running(c, act) => {
                let holding = matches!(
                    di.phase,
                    crate::dig_in::Phase::Sealed
                        | crate::dig_in::Phase::Open
                        | crate::dig_in::Phase::OnPillar
                );
                if holding {
                    self.dug_in_ticks += 1;
                }
                let c = if holding && c.pitch.is_none() {
                    Controls { yaw: toward, ..c }
                } else {
                    c
                };
                Some((c, act, DefendStatus::Running))
            }
            crate::dig_in::Status::Failed(why) => {
                self.notes.push(format!("dig in failed: {why}"));
                self.dig_in = None;
                self.dig_in_failed = true;
                None
            }
        }
    }

    // >>> 75e
    /// The foe blaze's flag and its touches on the bot, into its clock: a touch is a new hit of
    /// `mob_attack` by a blaze since the last read (the first read only marks where it stands).
    fn read_blaze_clock(&mut self, w: &World, tick: u64) {
        let charged = w
            .entities
            .get(&self.foe)
            .is_some_and(world::Entity::blaze_charged);
        let last = w
            .hits
            .iter()
            .rev()
            .find(|h| h.cause == Some(EntityKind::Blaze) && h.damage_type.contains("mob_attack"))
            .map(|h| h.at_tick);
        let (was, read) = self.blaze_touch_read;
        let touched = read && last.is_some() && last != was;
        self.blaze_touch_read = (last, true);
        self.blaze_clock.read(charged, touched, tick);
    }

    /// Whether the bot stays where it is in a blaze's touch, striking, instead of stepping off
    /// (the keep-off, blaze-fight wall 4): the one in touch at `at` is the foe, footwork is on, and
    /// the foe's clock says its touch cannot land within `blow_window` (it touched, or its volley
    /// ended, a moment ago). Noted at each start and counted.
    fn stays_in_touch(&mut self, w: &World, at: [f64; 3], tick: u64) -> bool {
        let foe_at = w.entities.get(&self.foe).map(|e| e.pos);
        let stay = self.kind == EntityKind::Blaze
            && foe_at == Some(at)
            && crate::footwork::FootRules::compiled().is_ok_and(|fr| {
                fr.enabled
                    && matches!(
                        self.blaze_clock.next(&fr.blaze, tick),
                        crate::strike::FoeNext::Due(n) if n > fr.blow_window
                    )
            });
        if stay {
            self.touch_stay_ticks += 1;
            if !self.touch_staying {
                self.touch_stays += 1;
                let next = crate::footwork::FootRules::compiled()
                    .map(|fr| self.blaze_clock.next(&fr.blaze, tick))
                    .ok();
                self.notes.push(format!(
                    "footwork: stay in the touch of {:?} {}, its touch spent ({next:?}, {:?})",
                    self.kind, self.foe, self.blaze_clock.turned
                ));
            }
        }
        self.touch_staying = stay;
        stay
    }
    // <<< 75e

    /// Whether the fight's foe is the only melee mob within the swarm radius; a crowd is noted
    /// once (`footwork: a crowd of N, its foe not let come`).
    fn lone_foe(&mut self, w: &World, fr: &crate::footwork::FootRules) -> bool {
        let n = crate::footwork::melee_near(w, fr, fr.swarm.radius).len();
        if n > 1 && !self.crowd_noted {
            self.crowd_noted = true;
            self.notes.push(format!(
                "footwork: a crowd of {n} melee foes within {}, {:?} {} not let come",
                fr.swarm.radius, self.kind, self.foe
            ));
        }
        n <= 1
    }

    /// The tick's footing applied: its keys on the fight's controls (facing the foe), its side
    /// kept, the shield asked up for a guard, its counts, and a note when the move changes.
    fn footwork(&mut self, f: crate::footwork::Footing, toward: f64, face: Controls) -> Controls {
        use crate::footwork::Move;
        let (forward, back, left, right) = f.mv.keys();
        let counts = &mut self.foot_counts;
        let changed = self.foot.is_none_or(|m| m.word() != f.mv.word());
        match f.mv {
            Move::Hold => {}
            Move::Circle(side) => {
                self.side = side;
                counts.circle_ticks += 1;
                counts.circles += u32::from(changed);
            }
            Move::Back(side) => {
                if let Some(side) = side {
                    self.side = side;
                }
                counts.back_ticks += 1;
                counts.backs += u32::from(changed);
            }
            Move::Guard => {
                self.guard_yaw = Some(toward);
                counts.guard_ticks += 1;
                counts.guards += u32::from(changed);
            }
            Move::Stand => {
                counts.stand_ticks += 1;
                counts.stands += u32::from(changed);
            }
        }
        // 75c: a back move up a step, noted at each start (the previous tick's move was not one).
        if f.climb {
            let counts = &mut self.foot_counts;
            counts.climb_ticks += 1;
            if !self.foot_climb {
                counts.climbs += 1;
                self.notes.push(format!(
                    "footwork: back up a step from {:?} {}, {:+.2} outside its reach, its blow {}",
                    self.kind,
                    self.foe,
                    f.gap,
                    f.due
                        .map_or("not seen yet".to_owned(), |n| format!("due in {n}"))
                ));
            }
        }
        self.foot_climb = f.climb;
        if changed && f.mv != Move::Hold {
            self.notes.push(format!(
                "footwork: {} on {:?} {}, {:+.2} outside its reach, its blow {}{}",
                f.mv.word(),
                self.kind,
                self.foe,
                f.gap,
                f.due
                    .map_or("not seen yet".to_owned(), |n| format!("due in {n}")),
                if f.off_level { ", off its level" } else { "" }
            ));
        }
        self.foot = Some(f.mv);
        Controls {
            forward: face.forward || forward,
            back,
            left,
            right,
            jump: face.jump || f.climb,
            sprint: false,
            ..face
        }
    }
    // <<< footwork (75)

    fn strike_in_passing(&mut self, w: &World, rules: &SurvivalRules, tick: u64) -> Option<Act> {
        let body = w.body?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let id = self.in_reach(w, eye)?;
        let at = w.entities.get(&id)?.pos;
        if w.entities.values().any(|e| {
            !e.dead && rules.neutral.contains(&e.kind) && distance(e.pos, at) <= SWEEP_NEAR
        }) {
            return None;
        }
        if let Some(wp) = crate::hunt::weapon(w) {
            match hold::toward(w, wp) {
                Hold::Held | Hold::Missing => {}
                Hold::Act(a) => return Some(a),
                Hold::Wait => return None,
            }
        }
        let ready = (crate::hunt::swing_ticks(w) * crate::dig::slowdown(w)).ceil() as u64 + 1;
        if self
            .last_swing
            .is_some_and(|t| tick.saturating_sub(t) < ready)
        {
            return None;
        }
        self.last_swing = Some(tick);
        self.swings += 1;
        self.passing_swings += 1;
        Some(Act::Attack { entity: id })
    }

    /// One tick of the defence. A shooter's fight steps out of a fireball's line first, its
    /// strikes going on (the server judges a strike by where the bot stands, not where it looks).
    pub fn step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
    ) -> (Controls, Option<Act>, DefendStatus) {
        self.guard_yaw = None; // footwork (75): asked again each tick
        // >>> #168 (docs/problems/trial-chamber.md): a shooter defend inside an active trial
        // chamber's alarm is a retreat away from the spawner: its skeletons come in a wave and
        // keep coming, and a fight on one (or cover from three) was shot down in 300 ticks
        // (race 48173091290 rs-l00-b03, rs-l01-b02). Noted once a defend.
        self.trial_from = None;
        if rules.ranged.contains(&self.kind)
            && let Some(body) = w.body
            && let Some(a) = crate::trial::alarm(w, body.pos, w.session.server_ticks)
        {
            self.trial_from = Some(a.pos);
            if self.stance == Stance::Fight {
                self.stance = Stance::Retreat;
            }
            if self.trial_turns == 0 {
                self.trial_turns = 1;
                self.notes.push(format!(
                    "trial: away from the spawner at {:?} {:.1} off, {:?} {} not fought (sign {} ticks ago)",
                    a.cell,
                    a.distance,
                    self.kind,
                    self.foe,
                    w.session.server_ticks.saturating_sub(a.at_tick)
                ));
            }
        }
        // <<< #168
        let (c, act, status) = self.step_inner(w, rules, tick);
        // No step of a defend goes into fire, whatever chose it (a route to cover, a flee, the
        // close-in): the fire escape moves the body out and the defend walked it back in every
        // other tick, 14 escapes and 18.5 to 0 in 220 ticks (race 45343411709), the same in the
        // whole-stage model (probe 45347050872, ticks 6,100 to 6,160). Wall 11.
        // A shooter in reach is struck whatever the defend is doing (walking to its post or to
        // cover, backing off): a blaze within 2 blocks follows its target and touches it every
        // second, and a bot walked 100 ticks with one at its back, 17.8 to 0, without a swing
        // (race 45346899542, ticks 3,120 to 3,220). Wall 12.
        let act = match act {
            None if status == DefendStatus::Running && rules.ranged.contains(&self.kind) => {
                self.strike_in_passing(w, rules, tick)
            }
            other => other,
        };
        let c = match w.body {
            Some(body) if c.forward && fire_ahead(w, body.pos, c.yaw) => {
                self.fire_held += 1;
                Controls {
                    forward: false,
                    ..c
                }
            }
            _ => c,
        };
        if status == DefendStatus::Running
            && self.stance == Stance::Fight
            && rules.ranged.contains(&self.kind)
            && rules.shooter_dodge
            && !self.walking_post
            && let Some(body) = w.body
            && let Some(yaw) = self.dodge(w, &body, tick)
        {
            let c = Controls {
                forward: true,
                jump: body.horizontal_collision,
                sneak: false,
                yaw,
                pitch: c.pitch,
                sprint: false,
                ..Controls::default()
            };
            return (c, act, status);
        }
        (c, act, status)
    }

    /// #171 (docs/problems/dig-in.md): a pressing foe no nearer than the defend's own live foe is
    /// not turned to. Race 48044024988 rs-l04-b04 had two zombies at 4 to 7, both past
    /// `defend_radius` and both of the kind that had just hit: the defend switched between them
    /// 35 times in 30 s, each switch clearing its retreat path, cover and no-way count, so the
    /// retreat began again every tick and the bot was struck down. Noted once a foe.
    fn kept_from(&mut self, w: &World, pos: [f64; 3], own: Option<f64>, id: i32) -> bool {
        let Some(own) = own else {
            return false;
        };
        let Some(d) = w.entities.get(&id).map(|e| distance(pos, e.pos)) else {
            return false;
        };
        if d < own {
            return false;
        }
        if self.kept_for != Some(id) {
            self.kept_for = Some(id);
            self.notes.push(format!(
                "defend kept on {:?} {} at {own:.1}: {id} presses at {d:.1}, no nearer",
                self.kind, self.foe
            ));
        }
        true
    }

    fn step_inner(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
    ) -> (Controls, Option<Act>, DefendStatus) {
        let still = Controls::default();
        let Some(body) = w.body else {
            return (still, None, DefendStatus::Done);
        };
        // >>> 76 (sprint wall L2, docs/problems/sprint.md): a creeper inside `flee_radius`
        // outranks any fight and any foe pressing the bot. Cold v2 (race 46157448809) lost 8 of 13
        // creeper deaths to a defend that fought a skeleton, zombie or witch, or switched to one
        // "it presses the bot", while a creeper lit its fuse a few blocks off. Since #70 (wall L4,
        // below) the turn itself is strafe's; this block keeps the count and the note.
        let creeper = creeper_within(w, rules, body.pos);
        let before = (self.foe, self.kind, self.stance);
        // <<< 76
        // >>> strafe (70): wall L4, widened (race 46223696211 rs-l00-b13: fighting a zombie and
        // a spider, it switched to the spider with creeper#455 at its fuse and died at 3700). A
        // never-fought foe within `flee_radius` is the defend's foe, whatever it was fighting:
        // turned to in Retreat, noted.
        if !rules.never_fight.contains(&self.kind)
            && let Some((nid, nd)) = never_fight_near(w, rules)
            && let Some(nkind) = w.entities.get(&nid).map(|e| e.kind)
        {
            self.notes.push(format!(
                "defend turned to {nkind:?} {nid} at {nd:.1} from {:?} {}: a never-fought foe \
                 within {:.1}",
                self.kind, self.foe, rules.flee_radius
            ));
            self.foe = nid;
            self.kind = nkind;
            self.stance = Stance::Retreat;
            self.last_health = mob_health(w, nid);
            self.last_hit_at = tick;
            self.faced_at = None;
            self.flee = None;
            self.cover = None;
            self.no_way = 0;
        }
        // <<< strafe (70)
        // >>> 76 (L2): the turn to a never-fought foe counted and noted as the creeper rank.
        if self.foe != before.0 && rules.never_fight.contains(&self.kind) {
            self.creeper_ranks += 1;
            let d = w.entities.get(&self.foe).map_or(0.0, |e| {
                (0..3)
                    .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                    .sum::<f64>()
                    .sqrt()
            });
            self.notes.push(format!(
                "creeper ranks first: {:?} {} at {d:.1} takes the defend from {:?} {} ({:?}); rank {}",
                self.kind, self.foe, before.1, before.0, before.2, self.creeper_ranks
            ));
            self.post = None;
            self.by_bow = false;
        }
        // <<< 76
        // A foe pressing the bot comes first: the defend turns to it while its own is farther
        // than `defend_radius` or gone (blaze-fight wall 6).
        let own = w
            .entities
            .get(&self.foe)
            .filter(|e| !e.dead)
            .map(|e| distance(body.pos, e.pos));
        // >>> strafe (70): wall L4. A never-fought foe's retreat is never dropped for a pressing
        // foe while one stands within `flee_radius`; the hold is noted once a pressing foe.
        let never_held = rules.never_fight.contains(&self.kind)
            && own.is_none_or(|d| d > rules.defend_radius)
            && never_fight_near(w, rules).is_some_and(|(nid, nd)| {
                if let Some((pid, pkind)) = pressing(w, rules, self.foe)
                    && self.held_for != Some(pid)
                {
                    self.held_for = Some(pid);
                    self.notes.push(format!(
                        "defend held on {:?} {} at {:.1}: {pkind:?} {pid} presses, a never-fought \
                         foe ({nid}) within {:.1} at {nd:.1}",
                        self.kind,
                        self.foe,
                        own.unwrap_or(f64::NAN),
                        rules.flee_radius
                    ));
                }
                true
            });
        // <<< strafe (70)
        if own.is_none_or(|d| d > rules.defend_radius)
            // >>> 76 (L2): never away from a creeper still inside its radius.
            && creeper.is_none()
            // <<< 76
            && !never_held // strafe (70): wall L4
            && let Some((id, kind)) = pressing(w, rules, self.foe)
            && !self.kept_from(w, body.pos, own, id)
        {
            self.notes.push(format!(
                "defend switched to {kind:?} {id} from {:?} {} at {:.1}: it presses the bot",
                self.kind,
                self.foe,
                own.unwrap_or(f64::NAN)
            ));
            self.foe = id;
            self.blaze_clock = crate::footwork::BlazeClock::default(); // 75e
            self.kind = kind;
            self.stance = stance_for(w, kind, rules);
            self.last_health = mob_health(w, id);
            self.last_hit_at = tick;
            self.faced_at = None;
            self.flee = None;
            self.cover = None;
            self.no_way = 0;
            self.touch_after_rods = false;
        }
        // The rods wanted held: a blaze is fought no longer; the spawner task walks the bot away
        // (two model seeds held 7 and died at the spawner afterwards). The same count the task
        // stays for (`rules.rods_wanted`, 9 while the brewing wants two: wall 17).
        // A blaze in touch is struck all the same: it hits once a second and follows the walk
        // (race 47298622476: b00 and b02 left with blazes 0.5 to 2 off, unanswered, and died in
        // 120 ticks). The leave walk goes on once it is out of touch or dead (wall 17).
        let touch = self.blaze_touch(w, body.pos);
        if self.kind == EntityKind::Blaze
            && crate::craft::count(w, data::ItemKind::BlazeRod) >= rules.rods_wanted
        {
            if !touch {
                self.notes
                    .push(format!("rods held: Blaze {} left alone", self.foe));
                return (still, None, DefendStatus::Done);
            }
            if !self.touch_after_rods {
                self.touch_after_rods = true;
                self.notes
                    .push(format!("rods held: Blaze {} in touch struck", self.foe));
            }
        }
        let Some(pos) = w.entities.get(&self.foe).filter(|e| !e.dead).map(|e| e.pos) else {
            return (still, None, DefendStatus::Done);
        };
        self.last_seen = pos;
        let eye_y = body.pos[1] + physics::EYE_HEIGHT;
        self.max_dy = self.max_dy.max(pos[1] - eye_y);
        if w.entities
            .get(&self.foe)
            .is_some_and(world::Entity::blaze_charged)
        {
            self.charged_ticks += 1;
        }
        // 75e: the foe blaze's touch clock, read every tick of the fight.
        if self.kind == EntityKind::Blaze {
            self.read_blaze_clock(w, tick);
        }
        let d = distance(body.pos, pos);
        let never = rules.never_fight.contains(&self.kind);
        let shooter = rules.ranged.contains(&self.kind) || self.fired_on;
        let reach = if never {
            rules.flee_clear - CLEAR_MARGIN
        } else if shooter {
            rules.ranged_radius
        } else {
            rules.defend_radius
        };
        if d > reach + CLEAR_MARGIN {
            return (still, None, DefendStatus::Done);
        }
        // #178: a standoff with a never-fought foe that neither closes nor is left behind ends.
        if never && self.standoff_ends(rules, &body, pos, d, tick) {
            return (still, None, DefendStatus::Done);
        }
        // The progress invariants: the danger line, a fight that lands nothing, a long fight.
        if self.stance == Stance::Fight {
            let health = mob_health(w, self.foe);
            if health
                .zip(self.last_health)
                .is_some_and(|(now, was)| now < was)
            {
                self.last_hit_at = tick;
                self.landed += 1;
            }
            self.last_health = health.or(self.last_health);
            // A shooter costs health while nothing lands, and its fire burns on after the hit:
            // less patience and an earlier line (blaze-fight walls 2 and 3).
            let patience = if shooter && !self.closing {
                rules.shooter_patience.min(NO_HIT_TICKS)
            } else {
                NO_HIT_TICKS
            };
            // close in (#168): a fight on a lone archer holds to the danger line.
            let line = if self.closing {
                crate::close_in::closing_line(rules)
            } else {
                retreat_line(w, rules)
            };
            let hurt = shooter && w.player.health.is_some_and(|h| h <= line);
            let stale = tick.saturating_sub(self.last_hit_at) > patience;
            if shooter && stale && !hurt && !in_danger(w, rules) {
                self.notes.push(format!(
                    "shooter left for the next: {:?} {} not struck in {patience} ticks, {:.1} over the eye at {d:.1}",
                    self.kind,
                    self.foe,
                    pos[1] - eye_y
                ));
                self.last_hit_at = self.started;
                return (still, None, DefendStatus::Done);
            }
            // footwork (75): a melee swarm is never fought.
            let foot_rules = crate::footwork::FootRules::compiled().ok();
            let swarmed = foot_rules
                .as_ref()
                .and_then(|fr| crate::footwork::swarm(w, fr));
            let small = foot_rules.as_ref().map_or(0, |fr| {
                let n = crate::footwork::small_near(w, fr, fr.swarm.radius).len();
                if n >= fr.swarm.count { n } else { 0 }
            });
            if swarmed.is_none() && small > 0 && !self.swarm_noted {
                self.swarm_noted = true;
                self.notes.push(format!(
                    "small swarm fought: {small} foes a shaft does not keep out, {:?} {} (health {:?})",
                    self.kind, self.foe, w.player.health
                ));
            }
            if let Some(n) = swarmed
                && !self.swarm_noted
            {
                self.swarm_noted = true;
                self.notes.push(format!(
                    "swarm: {n} melee foes near, {:?} {} not fought; retreat (health {:?})",
                    self.kind, self.foe, w.player.health
                ));
            }
            // 75i: the burn counted, noted once.
            let burned = burn_danger(w, rules, shooter);
            if burned && !self.burn_noted {
                self.burn_noted = true;
                self.notes.push(format!(
                    "footwork: burning at health {:?}: it counts as {:?}; {:?} {} not fought on",
                    w.player.health,
                    felt_health(w),
                    self.kind,
                    self.foe
                ));
            }
            if in_danger(w, rules)
                || burned
                || hurt
                || stale
                || swarmed.is_some()
                || tick.saturating_sub(self.started) > FIGHT_TICKS
            {
                self.stance = Stance::Retreat;
                if shooter {
                    self.notes.push(format!(
                        "shooter fight given up: health {:?} (line {}), {} ticks since a blow landed (patience {patience}), foe {:.1} over the eye at {d:.1}",
                        w.player.health,
                        retreat_line(w, rules),
                        tick.saturating_sub(self.last_hit_at),
                        pos[1] - eye_y
                    ));
                }
            }
        }
        let target = middle(pos);
        let toward = yaw_to(body.pos, target);
        match self.stance {
            Stance::Retreat => {
                // >>> footwork (75)
                if !never
                    && !shooter
                    && let Some(run) = self.dig_in_step(w, rules, tick, toward)
                {
                    return run;
                }
                // <<< footwork (75)
                // A melee foe in the bot's face is struck as it backs away from a fight that
                // went nowhere (overworld-leg wall 1). Never under the danger line: there the
                // retreat is only a retreat.
                // fx-late (blaze defend): a blaze in touch is struck too, under the danger line
                // as well: it flies after the retreat and strikes once a second (lane 4 of race
                // 48235950907 backed off from Blaze 20 at 0.6 off with 0 swings and died).
                let blaze_touch = self.kind == EntityKind::Blaze && self.blaze_touch(w, body.pos);
                let strike = if never
                    || (!blaze_touch && (rules.ranged.contains(&self.kind) || in_danger(w, rules)))
                {
                    None
                } else {
                    let a = self.retreat_strike(w, &body, target, tick);
                    if blaze_touch && matches!(a, Some(Act::Attack { .. })) {
                        self.touch_strikes += 1;
                        if self.touch_strikes == 1 {
                            self.notes.push(format!(
                                "retreat strikes Blaze {} in touch ({d:.1} off, health {:?})",
                                self.foe, w.player.health
                            ));
                        }
                    }
                    a
                };
                // >>> strafe (70): wall L3's coverage (docs/problems/sprint.md). Which path moves
                // the retreat, noted when it changes: before, only the first away step was, and a
                // routed flee or a straight one wrote nothing (race 46157448809).
                let had_route = self.flee.is_some();
                let (kind, foe) = (self.kind, self.foe);
                let path_note =
                    |path: &str, d: f64| format!("retreat path: {path}, {kind:?} {foe} at {d:.1}");
                // Wall L3's flip (race 46157448809 rs-l00-b13, tick 5600): one line both ways,
                // `NEVER_CLOSE`, swapped a route for away steps and back 8 times in 82 ticks, each
                // swap dropping the route. A route in use is held inside it down to
                // `route_held_within`; the hold is noted once, with its ticks, when it ends.
                // The hold lasts while the route does and the foe is past the lower line; its
                // ticks are those it mattered in, inside `NEVER_CLOSE`.
                // The hold never walks at the foe (replan probe 46207973042, b13 at 5600 on
                // c3eca0f2: a route held from 8.0 closed to 4.4, the bot facing the creeper).
                // Inside `NEVER_CLOSE` a route whose next waypoint is nearer the foe on the plane
                // than the body is dropped for the away steps, as before the hold.
                let flat_to_foe = |p: [f64; 3]| (p[0] - pos[0]).hypot(p[2] - pos[2]);
                // The closing check stands down only while the foe's way in is shut (a wall
                // placed, or no open way of seen cells two high), read again each tick: its
                // distance through stone is no step toward it (CI 46210049272: b12's stairs, under
                // a wall, read as closing on the creeper above and were never walked).
                let way_shut = never
                    && (d <= NEVER_CLOSE || self.way_out.standing_down)
                    && crate::retreat_out::shut(w, pos, body.pos);
                if way_shut && !self.way_out.standing_down {
                    // The wall's cell: the try still placing it (the block can stand before its
                    // "placed", CI 46211770077), else the last placed, else the ground's own.
                    let placing = match &self.way_out.run {
                        Some(crate::retreat_out::Try::Wall { cell, .. }) => Some(*cell),
                        Some(
                            crate::retreat_out::Try::Dig { .. }
                            | crate::retreat_out::Try::Pillar { .. },
                        )
                        | None => None,
                    };
                    let by = placing
                        .or(self.way_out.wall_at)
                        .map_or_else(|| "stone".to_owned(), |c| format!("{c:?}"));
                    self.notes.push(format!(
                        "retreat path: route closing ignored: way in shut by {by}"
                    ));
                    self.way_out.standing_down = true;
                } else if !way_shut && self.way_out.standing_down {
                    let n = path_note("route closing checked again: way in open", d);
                    self.notes.push(n);
                    self.way_out.standing_down = false;
                }
                let closes = if never && d <= NEVER_CLOSE && !way_shut {
                    self.flee
                        .as_ref()
                        .and_then(|(walk, _)| walk.waypoints.as_ref()?.get(walk.at).copied())
                        .map(|c| flat_to_foe([f64::from(c.0) + 0.5, 0.0, f64::from(c.2) + 0.5]))
                        .filter(|next| *next < flat_to_foe(body.pos))
                } else {
                    None
                };
                if let Some(next) = closes {
                    self.notes.push(format!(
                        "retreat path: route closes on {kind:?} {foe} ({:.1} -> {next:.1}), away steps",
                        flat_to_foe(body.pos)
                    ));
                    self.flee = None;
                }
                let holding = never && had_route && closes.is_none() && d > rules.route_held_within;
                if holding {
                    if d <= NEVER_CLOSE {
                        self.route_held += 1;
                    }
                } else if self.route_held > 0 {
                    let then = if had_route {
                        "away steps"
                    } else {
                        "the route ended"
                    };
                    let n = path_note(
                        &format!(
                            "route held {} ticks inside {NEVER_CLOSE:.1}, then {then}",
                            self.route_held
                        ),
                        d,
                    );
                    self.notes.push(n);
                    self.route_held = 0;
                }
                // A way out of a pocket under way (`retreat_out`: a dig, a wall or a pillar) runs
                // to its end; its end searches again at once.
                let out = crate::retreat_out::Numbers::of(rules);
                let out_label = format!("{kind:?} {foe} at {d:.1}");
                if never {
                    let mut said = Vec::new();
                    let r = self
                        .way_out
                        .step(w, &body, pos, out, tick, &mut said, &out_label);
                    self.notes.append(&mut said);
                    match r {
                        crate::retreat_out::Outcome::Running(c, act) => {
                            return (c, act, DefendStatus::Running);
                        }
                        crate::retreat_out::Outcome::Ended => self.fled_at = None,
                        crate::retreat_out::Outcome::Idle => {}
                    }
                }
                // The step away, only onto ground that runs on (`away_step_open`): into a dead
                // end it is no way away.
                let step_away = (never && d <= NEVER_CLOSE)
                    .then(|| away_step_open(w, &body, pos, rules.away_run))
                    .flatten();
                // A route dropped for closing on the foe, and no step away: the only way runs at
                // it, so the way out (a wall in its way in, a dig away) is judged now, before it
                // closes (70-parity's corridor: away steps ran into the dead end, the creeper on).
                if closes.is_some() && step_away.is_none() {
                    crate::retreat_out::say_only_route(
                        &mut self.way_out,
                        &mut self.notes,
                        format!(
                            "retreat way out: the only route closes on {kind:?} {foe} at {d:.1}"
                        ),
                    );
                    let (_, run) =
                        self.way_out
                            .now(w, &body, pos, out, tick, &mut self.notes, &out_label);
                    if let Some((c, act)) = run {
                        return (c, act, DefendStatus::Running);
                    }
                }
                // <<< strafe (70)
                // >>> E2 (issue 20, docs/problems/end-portal.md wall 12): a creeper near is never
                // struck and never walked back past: each tick the step of the sixteen that most
                // opens the distance from where it is now, onto a safe floor (race 45886255606
                // lane 0: the route away from its first cell led back past it in the portal room,
                // 9.3 to 3.4 in 20 ticks, dead at 20 health).
                if never
                    && d <= NEVER_CLOSE
                    && !holding // strafe (70)
                    && !self.way_out.opened // strafe (70): a way just opened is walked by route
                    && let Some(yaw) = step_away
                // strafe (70): onto ground that runs on
                {
                    self.away_steps += 1;
                    self.flee = None;
                    // >>> strafe (70)
                    if self.away_steps == 1 || had_route {
                        let n = path_note("away steps", d);
                        self.notes.push(n);
                    }
                    // <<< strafe (70)
                    if self.away_steps == 1 {
                        self.notes.push(format!(
                            "{:?} {} at {d:.1}: away steps, never struck (yaw {yaw:.0})",
                            self.kind, self.foe
                        ));
                    }
                    // A creeper keeps pace with a walk (issue 56, iron-kit walls 21, 28, 29): the
                    // step asks to sprint, and the pace gate keeps it off lava, drops and water.
                    return (
                        Controls {
                            forward: true,
                            jump: body.horizontal_collision || body.in_water,
                            sneak: false,
                            yaw,
                            pitch: None,
                            sprint: true,
                            ..Controls::default()
                        },
                        None,
                        DefendStatus::Running,
                    );
                }
                // <<< E2
                // From a shooter: out of every shooter's sight, not out of this one's reach.
                if shooter
                    && self.trial_from.is_none() // #168: out of the chamber, not into its cover
                    && let Some((c, act, status)) =
                        self.cover_step(
                            w,
                            &body,
                            d <= rules.defend_radius,
                            rules.fire_wall_blocks,
                            tick,
                        )
                {
                    // fx-late (blaze defend): a strike at a blaze in touch goes with the walk to
                    // cover when the cover has no act of its own (it was dropped: 0 swings).
                    return (c, act.or(strike), status);
                }
                // Along a route to beyond the reach, the way the tunnels go: straight away ran
                // bots into a tunnel's end with the creeper behind (wall 28).
                let foe_cell = crate::path::feet_cell(pos);
                let moved = self.flee.as_ref().is_some_and(|(_, c)| {
                    (c.0 - foe_cell.0)
                        .abs()
                        .max((c.1 - foe_cell.1).abs())
                        .max((c.2 - foe_cell.2).abs())
                        >= FLEE_REPLAN_BLOCKS
                });
                if moved {
                    self.flee = None;
                }
                // >>> strafe (70)
                let first_search = self.fled_at.is_none();
                let mut searched_none = false;
                // A route of no steps is the bot at the goal already, not a route: never taken up,
                // never noted, never a way out (70-planner's case i: "routed (route 0 steps)" and
                // "straight" in turn at 17.7, a note each search).
                let mut arrived = false;
                // <<< strafe (70)
                if self.flee.is_none()
                    && self
                        .fled_at
                        .is_none_or(|t| tick.saturating_sub(t) >= FLEE_RETRY_TICKS)
                {
                    self.fled_at = Some(tick);
                    // >>> strafe (70): wall L3 in the defend's own flee. First to ground that
                    // runs on `away_run` steps past the range (`Goal::AwayOpen`), never a pocket;
                    // none found, the plain way away as before. Race 46157448809 rs-l00-b12: a
                    // smelt cut by a creeper never reached the retreat loop's walk-out.
                    let range = reach + CLEAR_MARGIN + 1.0;
                    // >>> #168: from an active trial chamber, away from its spawner past its reach.
                    let (from, range) = match self.trial_from {
                        Some(sp) => (crate::path::feet_cell(sp), range.max(crate::trial::CLEAR)),
                        None => (foe_cell, range),
                    };
                    // <<< #168
                    let flee_walk = |goal| {
                        crate::walk::Walk::new(foe_cell, goal, crate::walk::Arrive::Goal, tick)
                    };
                    let mut walk = flee_walk(crate::path::Goal::AwayOpen {
                        pos: from,
                        range,
                        run: rules.away_run,
                    });
                    let open =
                        walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found);
                    if !open {
                        walk = flee_walk(crate::path::Goal::Away { pos: from, range });
                    }
                    // <<< strafe (70)
                    // >>> strafe (70)
                    let took = open || walk.route_now(w, tick);
                    let steps = walk.waypoints.as_ref().map_or(0, Vec::len);
                    // <<< strafe (70)
                    // >>> strafe (70): a route from a never-fought foe that passes nearer it
                    // than the bot stands, or inside `NEVER_CLOSE`, is no route: never taken up,
                    // and the way out is judged. The whole route, not its first step (probe
                    // 46216447540: a dead end's only route ran past the creeper; taken at 7.7, it
                    // walked the bot at it and dropped at 6.0, then again, a loop at its fuse).
                    let floor = flat_to_foe(body.pos).min(NEVER_CLOSE);
                    let route_closes = never
                        && !way_shut
                        && walk.waypoints.as_ref().is_some_and(|p| {
                            p.iter().any(|c| {
                                flat_to_foe([f64::from(c.0) + 0.5, 0.0, f64::from(c.2) + 0.5])
                                    < floor
                            })
                        });
                    // <<< strafe (70)
                    if took && steps == 0 {
                        arrived = true; // strafe (70)
                    } else if took && route_closes {
                        // >>> strafe (70)
                        searched_none = true;
                        crate::retreat_out::say_only_route(
                            &mut self.way_out,
                            &mut self.notes,
                            format!(
                                "retreat way out: the only route closes on {kind:?} {foe} at {d:.1}"
                            ),
                        );
                        // <<< strafe (70)
                    } else if took {
                        // >>> strafe (70): a route taken up (not a replan of one in use).
                        if !had_route {
                            let end = if open {
                                format!("open run {}", rules.away_run)
                            } else {
                                "no open run: plain away".to_owned()
                            };
                            let n = path_note(&format!("routed (route {steps} steps, {end})"), d);
                            self.notes.push(n);
                        }
                        // <<< strafe (70)
                        self.flee = Some((walk, foe_cell));
                    } else {
                        searched_none = true; // strafe (70)
                    }
                }
                // >>> strafe (70): no route away, from a never-fought foe, at this tick's search
                // (none found, or only a partial one that ends no farther than `ROOM_BLOCKS` from
                // where the bot stands): a way out of the pocket, at once (race 46157448809
                // rs-l00-b12 stood 3,600 ticks so).
                let searched_now = searched_none || self.fled_at == Some(tick);
                let no_room = self.flee.as_ref().is_none_or(|(walk, _)| {
                    walk.route != Some(crate::path::Status::Found)
                        && walk
                            .waypoints
                            .as_ref()
                            .and_then(|p| p.last())
                            .is_none_or(|end| {
                                let end = [f64::from(end.0) + 0.5, 0.0, f64::from(end.2) + 0.5];
                                let flat = |p: [f64; 3]| (p[0] - pos[0]).hypot(p[2] - pos[2]);
                                flat(end) <= flat(body.pos) + crate::retreat_out::ROOM_BLOCKS
                            })
                });
                if never && searched_now && no_room && !arrived {
                    let (started, run) =
                        self.way_out
                            .now(w, &body, pos, out, tick, &mut self.notes, &out_label);
                    if started {
                        self.flee = None;
                    }
                    if let Some((c, act)) = run {
                        return (c, act, DefendStatus::Running);
                    }
                }
                // <<< strafe (70)
                // >>> strafe (70)
                let mut route_ended = false;
                // <<< strafe (70)
                if let Some((walk, _)) = &mut self.flee {
                    let (c, status) = walk.step(w, tick);
                    if status == crate::walk::TaskStatus::Running {
                        return (c, strike, DefendStatus::Running);
                    }
                    self.flee = None;
                    route_ended = true; // strafe (70)
                    self.way_out.opened = false; // strafe (70): the way the dig opened is walked
                }
                // >>> strafe (70): straight or held back, from a route that ended or was dropped,
                // from the defend's first search, or after away steps, when a search finds none.
                let to_plain = route_ended
                    || (had_route && self.flee.is_none())
                    || (searched_none && (first_search || self.away_steps > 0));
                // <<< strafe (70)
                // No route: straight away from it, jumping what is in the way, unless lava or a
                // deep drop lies that way: then stand (wall 29).
                let away = (toward + 180.0) % 360.0;
                if !safe_ahead(w, &body, away) {
                    // >>> strafe (70)
                    if to_plain || self.held_back == 0 {
                        let n = path_note("held back", d);
                        self.notes.push(n);
                    }
                    // <<< strafe (70)
                    self.held_back += 1;
                    // >>> strafe (70): wall L6 (race 46803680664, lane 2: three bots shut in by
                    // the way out's walls stood held back from Spider 30 at 7.2, 19,000 ticks to
                    // the cap). A retreat from a fought kind that gains nothing and sees no blow
                    // either way for `retreat_stall_ticks` ends; the planner leaves a foe never
                    // struck alone a while unless its kind hits the bot. Never from a
                    // never-fought kind: there the retreat is the only answer.
                    if !never {
                        let now = StallMark {
                            tick,
                            d,
                            feet: body.pos,
                            health: w.player.health,
                            landed: self.landed,
                        };
                        let mark = *self.stall.get_or_insert(now);
                        let gain = rules.retreat_stall_gain;
                        let gained = d > mark.d + gain || distance(body.pos, mark.feet) > gain;
                        let blow = self.landed > mark.landed
                            || now
                                .health
                                .zip(mark.health)
                                .is_some_and(|(hp, then)| hp < then);
                        if gained || blow {
                            self.stall = Some(now);
                        } else if tick.saturating_sub(mark.tick) >= rules.retreat_stall_ticks {
                            self.notes.push(format!(
                                "retreat given up: held back {} ticks, {kind:?} {foe} at {d:.1} \
                                 (from {:.1}), no gain and no blow either way",
                                tick.saturating_sub(mark.tick),
                                mark.d
                            ));
                            self.stall = None;
                            return (still, None, DefendStatus::Done);
                        }
                    }
                    // <<< strafe (70)
                    return (
                        Controls { yaw: away, ..still },
                        strike,
                        DefendStatus::Running,
                    );
                }
                // >>> strafe (70)
                if to_plain {
                    let n = path_note("straight", d);
                    self.notes.push(n);
                }
                // <<< strafe (70)
                // Straight away asks to sprint as the route does (issue 56). A strike on the way
                // ends the sprint (a knock-back hit, `Player.causeExtraKnockback`); the wish is
                // held, so the body starts it again the next tick.
                (
                    Controls {
                        forward: true,
                        jump: body.horizontal_collision || body.in_water,
                        sneak: false,
                        yaw: away,
                        pitch: None,
                        sprint: true,
                        ..Controls::default()
                    },
                    strike,
                    DefendStatus::Running,
                )
            }
            Stance::Fight => {
                let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
                let out_of_reach = if shooter {
                    box_distance(eye, pos) > STRIKE_REACH || !sight(w, eye, target)
                } else {
                    distance(eye, target) > STRIKE_REACH
                };
                // A shooter's fight with its foe out of reach strikes whichever of the kind is in
                // reach, measured to the box: the one it set out for may sit on a roof while
                // another hovers beside it. A foe in reach is kept (no flipping between two).
                if shooter
                    && out_of_reach
                    && let Some(id) = self.in_reach(w, eye)
                    && id != self.foe
                {
                    self.notes
                        .push(format!("struck {id} in reach, not {}", self.foe));
                    self.foe = id;
                    self.blaze_clock = crate::footwork::BlazeClock::default(); // 75e
                    self.last_health = mob_health(w, id);
                    self.faced_at = None;
                    let at = w.entities.get(&id).map_or(pos, |e| e.pos);
                    return (
                        Controls {
                            yaw: yaw_to(body.pos, middle(at)),
                            ..still
                        },
                        None,
                        DefendStatus::Running,
                    );
                }
                let face = Controls {
                    yaw: toward,
                    ..still
                };
                // A blaze is fought from its spawner's deck (wall 10): off the deck the fight
                // walks a route to the deck cell nearest the foe; on it, no step leaves it.
                // The spawner is looked up once a fight (a scan of the sightings round the bot).
                let post = *self.spawner.get_or_insert_with(|| spawner_near(w));
                let post = post.filter(|_| self.kind == EntityKind::Blaze);
                let feet = crate::path::feet_cell(body.pos);
                if let Some(sp) = post
                    && !on_post(feet, sp)
                {
                    if self.post.is_none()
                        && self
                            .posted_at
                            .is_none_or(|t| tick.saturating_sub(t) >= FLEE_RETRY_TICKS)
                    {
                        self.posted_at = Some(tick);
                        // #219: not onto a deck more than `POST_EYES` shooters see; the fight
                        // stays where it is (in cover, the blazes come one at a time).
                        let (open, fewest) =
                            open_post_cells(w, sp, pos, &crate::cover::shooters(w));
                        if open.is_empty()
                            && let Some(n) = fewest
                        {
                            self.post_refused += 1;
                            self.notes.push(format!(
                                "fight post refused: {n} shooters or more see every cell of the deck of the spawner at {sp:?} (over {POST_EYES}); the fight stays off it, {} in the fight",
                                self.post_refused
                            ));
                        }
                        for c in open.into_iter().take(COVER_TRIES) {
                            let mut walk = crate::walk::Walk::new(
                                c,
                                crate::path::Goal::Block { pos: c },
                                crate::walk::Arrive::Goal,
                                tick,
                            );
                            if walk.route_now(w, tick)
                                && walk.route == Some(crate::path::Status::Found)
                            {
                                self.notes.push(format!(
                                    "fight post at {c:?} from {feet:?}: the deck of the spawner at {sp:?}"
                                ));
                                self.post = Some(walk);
                                break;
                            }
                        }
                    }
                    if let Some(walk) = &mut self.post {
                        let (c, status) = walk.step(w, tick);
                        if status != crate::walk::TaskStatus::Running {
                            self.post = None;
                        }
                        self.walking_post = true;
                        return (c, None, DefendStatus::Running);
                    }
                }
                self.walking_post = false;
                // Fire beside the feet on the deck: to the nearest deck cell with none round it
                // (blaze-fight wall 18). Counted in the fight's note.
                if let Some(sp) = post
                    && on_post(feet, sp)
                    && fire_near(w, feet)
                    && let Some(c) = post_cells(w, sp, body.pos).into_iter().next()
                {
                    let at = [f64::from(c.0) + 0.5, body.pos[1], f64::from(c.2) + 0.5];
                    let yaw = yaw_to(body.pos, at);
                    if !fire_ahead(w, body.pos, yaw) {
                        self.fire_steps += 1;
                        let act = self.strike_in_passing(w, rules, tick);
                        return (
                            Controls {
                                forward: true,
                                jump: body.horizontal_collision,
                                sneak: false,
                                yaw,
                                pitch: None,
                                sprint: false,
                                ..Controls::default()
                            },
                            act,
                            DefendStatus::Running,
                        );
                    }
                }
                // A shooter in touch is stepped away from, the strikes going on: its touch costs
                // more than its fireballs (blaze-fight wall 4).
                // 75e: not while the foe blaze's touch is spent (`stays_in_touch`): it is struck.
                let face = match self
                    .in_touch(w, body.pos)
                    .filter(|_| shooter && rules.shooter_keep_off)
                    .filter(|at| !self.stays_in_touch(w, *at, tick))
                {
                    Some(at) => {
                        let away = (yaw_to(body.pos, middle(at)) + 180.0) % 360.0;
                        self.kept_off += 1;
                        Controls {
                            forward: safe_step(w, body.pos, away),
                            jump: body.horizontal_collision,
                            yaw: away,
                            ..still
                        }
                    }
                    None => face,
                };
                // On the deck with the foe out of reach, a rod lying on the deck is walked onto
                // first: the fight would hold the bot where it stands while rods lay a cell or two
                // off (wall 15).
                if out_of_reach
                    && let Some(sp) = post
                    && on_post(feet, sp)
                    && let Some(rod) = rod_on_deck(w, sp, body.pos)
                {
                    let yaw = yaw_to(body.pos, rod);
                    let rad = yaw.to_radians();
                    let ahead = crate::path::feet_cell([
                        body.pos[0] - rad.sin() * 0.9,
                        body.pos[1],
                        body.pos[2] + rad.cos() * 0.9,
                    ]);
                    if on_post(ahead, sp) && safe_step(w, body.pos, yaw) {
                        if self.rod_steps == 0 {
                            self.notes.push(format!(
                                "rod on the deck at {:?}: stepped to while {:?} {} is out of reach",
                                crate::path::feet_cell(rod),
                                self.kind,
                                self.foe
                            ));
                        }
                        self.rod_steps += 1;
                        return (
                            Controls {
                                forward: true,
                                jump: body.horizontal_collision,
                                sneak: false,
                                yaw,
                                pitch: None,
                                sprint: false,
                                ..Controls::default()
                            },
                            None,
                            DefendStatus::Running,
                        );
                    }
                }
                // >>> footwork (75): a melee foe coming is met from where the bot stands, backing
                // out of its reach when it must (docs/problems/footwork.md "The close-in"). A lone
                // foe only: in a crowd the wait let the others strike (75b, paired race 47024662555).
                if out_of_reach
                    && !shooter
                    && let Ok(fr) = crate::footwork::FootRules::compiled()
                    && fr.enabled
                    && crate::footwork::gap(w, self.foe, &fr).is_some_and(|g| g < fr.let_come)
                    && self.lone_foe(w, &fr)
                    && let Some(f) = crate::footwork::choose(
                        w,
                        &body,
                        &crate::footwork::Foe {
                            pos,
                            kind: self.kind,
                            next: crate::strike::FoeNext::Unknown,
                        },
                        self.side,
                        crate::shield::held(w),
                        &fr,
                    )
                {
                    self.faced_at = None;
                    if self.let_come == 0 {
                        self.notes.push(format!(
                            "footwork: let {:?} {} come, {:+.2} outside its reach",
                            self.kind, self.foe, f.gap
                        ));
                    }
                    self.let_come += 1;
                    let f = match f.mv {
                        crate::footwork::Move::Circle(_) => crate::footwork::Footing {
                            mv: crate::footwork::Move::Hold,
                            ..f
                        },
                        _ => f,
                    };
                    // A foe that does not come is closed in on after all.
                    if self.let_come <= LET_COME_TICKS {
                        let c = self.footwork(f, toward, face);
                        return (c, None, DefendStatus::Running);
                    }
                }
                // <<< footwork (75)
                if out_of_reach {
                    // Close in, facing it, unless lava or a deep drop lies between: then wait for
                    // it facing it (wall 29). A shooter's fight steps only onto a floor, never
                    // into fire (blaze-fight wall 4).
                    self.faced_at = None;
                    let rad = toward.to_radians();
                    let ahead = crate::path::feet_cell([
                        body.pos[0] - rad.sin() * 0.9,
                        body.pos[1],
                        body.pos[2] + rad.cos() * 0.9,
                    ]);
                    let stays = post.is_none_or(|sp| !on_post(feet, sp) || on_post(ahead, sp));
                    let safe = if shooter {
                        stays && safe_step(w, body.pos, toward)
                    } else {
                        // Any fight's close-in stays out of fire: the fire escape and a defend
                        // on a wither skeleton cut each other every tick across a fire cell,
                        // 20 to 2.3 health with no swing (the fire arena, probe 45343436986).
                        safe_ahead(w, &body, toward) && !fire_ahead(w, body.pos, toward)
                    };
                    // close in (#168): an archer near with no straight step is walked to by a
                    // route before it counts as no way.
                    if shooter
                        && (!safe || pos[1] - eye_y > STRIKE_REACH)
                        && crate::close_in::routes(self.kind, d)
                        && let Some(r) = self.close_route(w, pos, pos[1] - eye_y, d, tick)
                    {
                        return r;
                    }
                    // A shooter with no step toward it, or over the reach, is answered from
                    // cover after a second, not stood under (blaze-fight wall 6).
                    if shooter && (!safe || pos[1] - eye_y > STRIKE_REACH) {
                        self.no_way += 1;
                        if self.no_way >= NO_WAY_TICKS {
                            // The foe waits (the planner leaves a foe never struck alone a
                            // while) and the next one is taken: no retreat with health whole.
                            self.last_hit_at = self.started;
                            self.given_up = true;
                            self.notes.push(format!(
                                "shooter fight given up: no way to {:?} {} for {} ticks, {:.1} over the eye at {d:.1}",
                                self.kind,
                                self.foe,
                                self.no_way,
                                pos[1] - eye_y
                            ));
                        }
                    }
                    if self.given_up {
                        return (face, None, DefendStatus::Done);
                    }
                    // A shooter out of straight reach (over `STRIKE_REACH` off the eye in
                    // height) is not stepped toward: the straight step ends in a wall or a
                    // drop and never gets there (#328: 20 ticks of forward against a basalt
                    // wall slid a bot off its ledge, y 70 to lava at y 29).
                    // A foe that bobs about the reach (a blaze at 2.9 to 3.1) flickers the
                    // test, so a wall two high dead ahead holds the step too (#328, race
                    // 48439094756 lane 0: the same slide at 3.0 over the eye).
                    let walled = shooter && walled_ahead(w, &body, toward);
                    let off_reach = shooter && (pos[1] - eye_y > STRIKE_REACH || walled);
                    if off_reach && self.held_note_at != Some(self.foe) {
                        self.held_note_at = Some(self.foe);
                        self.notes.push(format!(
                            "close in held: {:?} {} {:.1} over the eye, {} (defend)",
                            self.kind,
                            self.foe,
                            pos[1] - eye_y,
                            if walled {
                                "a wall ahead"
                            } else {
                                "no straight step"
                            }
                        ));
                    }
                    if !safe || off_reach {
                        self.held_back += 1;
                        return (face, None, DefendStatus::Running);
                    }
                    return (
                        Controls {
                            forward: true,
                            jump: body.horizontal_collision,
                            sneak: false,
                            yaw: toward,
                            pitch: None,
                            sprint: false,
                            ..Controls::default()
                        },
                        None,
                        DefendStatus::Running,
                    );
                }
                self.no_way = 0;
                self.let_come = 0;
                if let Some(wp) = crate::hunt::weapon(w) {
                    match hold::toward(w, wp) {
                        Hold::Held | Hold::Missing => {}
                        Hold::Act(a) => return (face, Some(a), DefendStatus::Running),
                        Hold::Wait => return (face, None, DefendStatus::Running),
                    }
                }
                // No swing while a neutral mob stands in the sweep: a sweep that caught a
                // zombified piglin brought its blow of 5 and the bot's death (blaze-fight wall 5).
                let swept = shooter
                    && w.entities.values().any(|e| {
                        !e.dead
                            && rules.neutral.contains(&e.kind)
                            && distance(e.pos, pos) <= SWEEP_NEAR
                    });
                if swept {
                    self.sweeps_held += 1;
                    return (face, None, DefendStatus::Running);
                }
                let faced = *self.faced_at.get_or_insert(tick);
                // >>> crit (74)
                // Each blow as `strike::when` says (docs/problems/crits.md): a jump timed so the
                // charged swing lands on the arc's fall, a critical one, half as much again (9 for
                // 6 with an iron sword: a blaze's 20 in three blows, not four; blaze-fight wall
                // 8), or a plain blow with its reason. Never a jump under the danger line, with
                // two foes in reach, at a creeper, at an edge or under a low ceiling. A shooter's
                // fight jumps only with `shooter_crit`. The swing is the fight's own pacing.
                let weapon = crate::strike::Weapon::of(w, self.last_swing, tick);
                // The fight's own reach gate above measures a melee foe from the eye to its
                // middle (`target`), a shooter to its box: the helper is given the same measure,
                // so it jumps only with the foe in that reach from every tick of the rise.
                let (at, half, height) = if shooter {
                    (pos, SHOOTER_HALF_WIDTH, SHOOTER_HEIGHT)
                } else {
                    (target, 0.0, 0.0)
                };
                let target = crate::strike::Target::of(self.kind, false, at, half, height);
                let crit_rules = crate::strike::CritRules::compiled();
                // The foe's swings, read each tick of the strike: its arm swing or a hit on the
                // bot by its kind, a change in either a new swing. A gap since the last read puts
                // the swing at the earliest tick it could have been (the blow then due soonest).
                let marks = (
                    w.entities.get(&self.foe).and_then(|e| e.swung_at),
                    w.hits
                        .iter()
                        .rev()
                        .find(|h| h.cause == Some(self.kind))
                        .map(|h| h.at_tick),
                );
                let (swung, hit, read_at) = self.foe_marks;
                if read_at.is_some() && (marks.0 != swung || marks.1 != hit) {
                    self.foe_swing_at = Some(read_at.map_or(tick, |r| (r + 1).min(tick)));
                }
                // footwork (75): a blow of its kind landed on the bot, the fight in reach.
                if read_at.is_some() && marks.1 != hit && marks.1.is_some() {
                    self.foot_counts.taken += 1;
                }
                self.foe_marks = (marks.0, marks.1, Some(tick));
                let foe_next = match (&crit_rules, self.foe_swing_at) {
                    _ if shooter => crate::strike::FoeNext::NotMelee,
                    (Ok(cr), Some(at)) => {
                        crate::strike::FoeNext::Due((at + cr.foe_attack_every).saturating_sub(tick))
                    }
                    (Ok(_) | Err(_), _) => crate::strike::FoeNext::Unknown,
                };
                let guard = crate::strike::Guard {
                    danger_health: rules.danger_health,
                    blow: &[],
                    reach: STRIKE_REACH,
                    foe_next,
                };
                let choice = match &crit_rules {
                    // A charged swing that has waited `CRIT_WAIT` twice over for its fall is
                    // struck plain where it is (a progress invariant: a crit is never a reason
                    // for no blow).
                    Ok(_) if weapon.due == 0 && self.crit_wait >= 2 * CRIT_WAIT => {
                        crate::strike::plain_now(
                            &body,
                            &target,
                            &weapon,
                            &guard,
                            crate::strike::Plain::Waited,
                        )
                    }
                    Ok(cr) if !shooter || rules.shooter_crit => {
                        crate::strike::when(w, &body, &target, &weapon, &guard, cr)
                    }
                    Ok(_) | Err(_) => crate::strike::plain_now(
                        &body,
                        &target,
                        &weapon,
                        &guard,
                        crate::strike::Plain::Off,
                    ),
                };
                self.crit_wait = if weapon.due == 0 {
                    self.crit_wait + 1
                } else {
                    0
                };
                // >>> footwork (75)
                // The feet against a melee foe (`footwork::choose`, docs/problems/footwork.md):
                // out of its reach while its blow is due, across its approach while the charge
                // fills, the shield up with no way back.
                let footing = match crate::footwork::FootRules::compiled() {
                    Ok(fr) if !shooter && fr.enabled => crate::footwork::choose(
                        w,
                        &body,
                        &crate::footwork::Foe {
                            pos,
                            kind: self.kind,
                            next: foe_next,
                        },
                        self.side,
                        crate::shield::held(w),
                        &fr,
                    ),
                    Ok(_) | Err(_) => None,
                };
                let choice = match footing.map(|f| f.mv) {
                    // A jump commits the body to its arc: not while backing out of a blow.
                    Some(crate::footwork::Move::Back(_))
                        if choice == crate::strike::Strike::Jump =>
                    {
                        crate::strike::plain_now(
                            &body,
                            &target,
                            &weapon,
                            &guard,
                            crate::strike::Plain::FoeDue,
                        )
                    }
                    _ => choice,
                };
                let face = match footing {
                    Some(f) => self.footwork(f, toward, face),
                    None => {
                        self.foot = None;
                        self.foot_climb = false;
                        face
                    }
                };
                if footing.is_some_and(|f| f.mv == crate::footwork::Move::Guard) {
                    // The blow falls on the shield; the strike waits for it.
                    return (face, None, DefendStatus::Running);
                }
                // <<< footwork (75)
                let face = Controls {
                    jump: face.jump || choice == crate::strike::Strike::Jump,
                    ..face
                };
                if tick > faced
                    && let crate::strike::Strike::Hit(blow) = choice
                {
                    if let Some(n) = choice.note() {
                        self.notes
                            .push(format!("{n} on {:?} {}", self.kind, self.foe));
                    }
                    self.falling_swings += u32::from(blow == crate::strike::Blow::Crit);
                    self.crit_wait = 0;
                    self.last_swing = Some(tick);
                    self.swings += 1;
                    return (
                        face,
                        Some(Act::Attack { entity: self.foe }),
                        DefendStatus::Running,
                    );
                }
                // <<< crit (74)
                (face, None, DefendStatus::Running)
            }
        }
    }
}

/// How long after a defend ended behind its wall the leave still holds: the 600 ticks the
/// director's proof reads ("closed the line and lived 600 ticks"). Past it the shooter may be
/// anywhere, and the row's own way decides.
pub const WALL_LEAVE_TICKS: u64 = 600;

/// The heading of a level tunnel from `feet` away from a shooter at `from`: along the axis the
/// two are further apart on, so the wall placed stays between them; east when on one column.
pub fn away_heading(feet: crate::path::Cell, from: crate::path::Cell) -> (i32, i32) {
    let (dx, dz) = (feet.0 - from.0, feet.2 - from.2);
    if dx.abs() >= dz.abs() {
        (if dx < 0 { -1 } else { 1 }, 0)
    } else {
        (0, if dz < 0 { -1 } else { 1 })
    }
}

/// What a bot behind its wall does next (under-fire wall 9): a meal first when food is held and
/// it is hurt or not full, once; then the tunnel away under rock; under the open sky the row's
/// own way, with the wall behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallNext {
    Eat,
    Tunnel((i32, i32)),
    Open,
}

/// The pure choice behind `Plan::wall_leave`.
pub fn wall_next(
    feet: crate::path::Cell,
    from: crate::path::Cell,
    can_eat: bool,
    ate: bool,
    open_sky: bool,
) -> WallNext {
    if can_eat && !ate {
        WallNext::Eat
    } else if open_sky {
        WallNext::Open
    } else {
        WallNext::Tunnel(away_heading(feet, from))
    }
}

impl crate::Plan {
    /// At a choice after a defend that ended behind a wall it placed: eat if it can, then leave
    /// by a level tunnel away from the shooter (noted "left by"). `None` with no such defend,
    /// past `WALL_LEAVE_TICKS`, or under the open sky (noted).
    pub(crate) fn wall_leave(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
    ) -> Option<crate::Task> {
        let (foe, kind, from, at, ate) = self.wall_left?;
        let body = w.body?;
        if tick.saturating_sub(at) > WALL_LEAVE_TICKS {
            self.wall_left = None;
            return None;
        }
        let feet = crate::path::feet_cell(body.pos);
        let food = crate::eat::best_food(w, rules);
        let hurt = w.player.health.is_some_and(|h| h < 20.0);
        let room = w.player.food.is_some_and(|f| f < 20);
        let can_eat = food.is_some() && hurt && room;
        match wall_next(feet, from, can_eat, ate, world::stage::open_sky(w)) {
            WallNext::Eat => {
                let item = food?;
                self.wall_left = Some((foe, kind, from, at, true));
                self.note(
                    tick,
                    format!("eat behind the wall against {kind:?} {foe}"),
                    format!(
                        "health {:?}, food {:?}; {} held; at {feet:?}",
                        w.player.health,
                        w.player.food,
                        item.name().unwrap_or_default()
                    ),
                );
                Some(crate::Task::Eat(crate::eat::Eat::new(w, item, tick)))
            }
            WallNext::Open => {
                self.wall_left = None;
                self.note(
                    tick,
                    format!("left by the row's own way from the wall against {kind:?} {foe}"),
                    format!("under the open sky at {feet:?}: no tunnel; shooter last at {from:?}"),
                );
                None
            }
            WallNext::Tunnel(dir) => {
                self.wall_left = None;
                self.note(
                    tick,
                    format!("left by a level tunnel heading {dir:?} away from {kind:?} {foe}"),
                    format!(
                        "from {feet:?}, shooter last at {from:?}; health {:?}",
                        w.player.health
                    ),
                );
                Some(crate::Task::Stairs(Box::new(crate::stairs::Stairs::level(
                    dir, tick,
                ))))
            }
        }
    }
}
