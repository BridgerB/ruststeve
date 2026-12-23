//! Close in on a lone archer (#168; docs/problems/under-fire.md wall 6).
//!
//! Wide race 47819125662 lost 9 bots to skeleton arrows, every one in a retreat-to-cover loop
//! with its shooter 2 to 10.4 blocks off: the cover broke as the skeleton walked, the bot
//! stood "in cover" and took the next arrow there (rs-l05-b01 three times in one cell), 4 or 5
//! arrows from 20 or 16 health. A skeleton has 20 health and a sword kills it in 4 to 5 blows;
//! a player at that range walks in and kills it. Two pieces:
//!
//! - `lone`: under fire from a single bow shooter within `CLOSE_IN_RANGE` with health over
//!   `shooter_retreat_health`, the defend is a fight, not a retreat to cover. The fight then
//!   holds to the danger line (`closing_line`), not the shooter's retreat line, so the first
//!   arrow on the way in does not turn it back into the loop.
//! - `route`: a bow shooter's close-in whose straight step is unsafe (a ledge, a step up, a
//!   hole) walks a route to it instead of counting "no way" and giving up after a second
//!   (rs-l04-b09: given up at 8.2 off, 1.5 over the eye, at 20 health; then cover, then dead).

use data::EntityKind;
use world::World;

use crate::make::SurvivalRules;
use crate::path::{Cell, Goal};

/// The farthest a lone archer is closed in on: wide race 47819125662's bow deaths were shot
/// from 2 to 10.4 off; past 10 the walk in takes two or three arrows (a skeleton draws 20 to 40
/// ticks a shot, a walk covers 4.3 blocks a second) before a blow can land.
pub const CLOSE_IN_RANGE: f64 = 10.0;

/// How near the route's end is to the archer: a sword reaches 3, and the fight's own straight
/// close-in takes the last block.
pub const ROUTE_NEAR: f64 = 2.0;

/// The bow shooters that see the body within `ranged_radius`.
fn seeing(w: &World, rules: &SurvivalRules) -> usize {
    let Some(body) = w.body else {
        return 0;
    };
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
        })
        .filter(|e| crate::defend::distance(body.pos, e.pos) <= rules.ranged_radius)
        .filter(|e| crate::cover::seen_body(w, &[crate::cover::shooter_eye(e.pos)], body.pos))
        .count()
}

/// Under fire from one bow shooter alone, within `CLOSE_IN_RANGE`, with health over the
/// shooter's retreat line: the shooter, its kind and distance, to be fought.
pub fn lone(w: &World, rules: &SurvivalRules) -> Option<(i32, EntityKind, f64)> {
    let fire = crate::defend::under_fire(w, rules)?;
    let healthy = w
        .player
        .health
        .is_some_and(|h| h > rules.shooter_retreat_health);
    (healthy && fire.2 <= CLOSE_IN_RANGE && seeing(w, rules) == 1).then_some(fire)
}

/// How near a lone archer is "at hand": a sword's reach and a step and a half. Race 51370327079
/// rs-l00-b13's skeleton stood 1.6 to 4.4 off for 500 ticks while the bot, at 12 then 9 health,
/// retreated "to cover" seven times, placed 16 blocks and never swung (under-fire wall 9).
pub const AT_HAND: f64 = crate::defend::STRIKE_REACH + 1.5;

/// Under fire from one bow shooter alone within `AT_HAND`, at or under the shooter's retreat
/// line but over the danger line: fought where it stands. There is nothing to close and no
/// cover from a mob that walks round a block in a second; under the danger line the retreat
/// stays (never a fight under danger health).
pub fn at_hand(w: &World, rules: &SurvivalRules) -> Option<(i32, EntityKind, f64)> {
    let fire = crate::defend::under_fire(w, rules)?;
    let over = w.player.health.is_some_and(|h| h > rules.danger_health);
    (over && fire.2 <= AT_HAND && seeing(w, rules) == 1).then_some(fire)
}

/// The same for a foe the defend chose within its radius, shot at yet or not: `foe` is a bow
/// shooter within `AT_HAND`, the only one that sees the body, and health is over the danger
/// line. A skeleton at 3 blocks with a line looses within a second.
pub fn at_hand_of(w: &World, rules: &SurvivalRules, foe: i32) -> bool {
    let (Some(body), Some(e)) = (w.body, w.entities.get(&foe)) else {
        return false;
    };
    !e.dead
        && crate::defend::BOW_SHOOTERS.contains(&e.kind)
        && rules.ranged.contains(&e.kind)
        && crate::defend::distance(body.pos, e.pos) <= AT_HAND
        && w.player.health.is_some_and(|h| h > rules.danger_health)
        && seeing(w, rules) == 1
}

/// How far a group of archers is left from: an arrow's useful range, as `shield::ARROW_RANGE`.
pub const GROUP_RANGE: f64 = 24.0;

/// How many archers with a line make a group: two. Race 51370327079's rs-l01-b00 and
/// rs-l01-b08 had four and five skeletons facing them 140 and 60 ticks before the first arrow
/// and were dead 80 ticks after it, walls or no walls.
pub const GROUP: usize = 2;

/// Ticks before a group is answered again: the fire hold's clear time, so a leave that found
/// no cover is not begun every tick.
pub const GROUP_RETRY_TICKS: u64 = 200;

/// In the overworld, `GROUP` or more bow shooters within `GROUP_RANGE` with a line to the
/// body, arrows or none yet: the nearest, its kind and distance, and how many. A place to
/// leave, not to wall or fight in (under-fire wall 9).
pub fn group(w: &World, rules: &SurvivalRules) -> Option<(i32, EntityKind, f64, usize)> {
    let body = w.body?;
    if !w
        .dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:overworld")
    {
        return None;
    }
    let seen: Vec<(f64, i32, EntityKind)> = w
        .entities
        .iter()
        .filter(|(_, e)| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
        })
        .map(|(id, e)| (crate::defend::distance(body.pos, e.pos), *id, e.kind, e.pos))
        .filter(|(d, ..)| *d <= GROUP_RANGE.min(rules.ranged_radius))
        .filter(|(.., p)| crate::cover::seen_body(w, &[crate::cover::shooter_eye(*p)], body.pos))
        .map(|(d, id, k, _)| (d, id, k))
        .collect();
    let n = seen.len();
    seen.into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .filter(|_| n >= GROUP)
        .map(|(d, id, k)| (id, k, d, n))
}

/// The health a closing fight on a bow shooter holds to: the danger line. Over it the fight
/// goes on with the archer near (an arrow is 3 to 4 health; the retreat line at 13 turned
/// every fight back after one).
pub fn closing_line(rules: &SurvivalRules) -> f32 {
    rules.danger_health
}

/// Whether a fight on `kind` at `d` may walk a route in: a bow shooter within `CLOSE_IN_RANGE`.
pub fn routes(kind: EntityKind, d: f64) -> bool {
    crate::defend::BOW_SHOOTERS.contains(&kind) && d <= CLOSE_IN_RANGE
}

/// A route to within `ROUTE_NEAR` of the archer's cell, when there is one.
pub fn route(w: &World, foe: Cell, tick: u64) -> Option<crate::walk::Walk> {
    let mut walk = crate::walk::Walk::new(
        foe,
        Goal::Near {
            pos: foe,
            range: ROUTE_NEAR,
        },
        crate::walk::Arrive::Goal,
        tick,
    );
    (walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found)).then_some(walk)
}
