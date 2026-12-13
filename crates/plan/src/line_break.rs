//! The line broken when cover fails (#168; docs/problems/under-fire.md wall 7).
//!
//! The exact case `cases/168-arrow-skeleton` (rs-l03-b04 of race 48957518927): one skeleton 5.6
//! to 8.8 blocks off, five retreats to cover in 140 ticks, each ended "in cover: none of 1
//! shooters sees the bot" and each followed within 2 to 26 ticks by "under fire: Skeleton sees
//! the bot" and another retreat; 14 health to dead in 200 ticks, no swing. A cover cell is judged
//! from its middle and the shooter walks: the bot chased cover cell to cell in the shooter's
//! sight. A shield raised there held bots in the line longer and lost more (shield wall 5).
//!
//! So when cover has failed once (the hold after a retreat from fire is on, the bot stands
//! idle, and the same shooter has a line to it again within `FAILED_TICKS`), the bot stops
//! walking and breaks the line where it stands: a held block into each cell the shooter's line
//! comes in through (`cover::shelter_block`, the Nether's shelter), one click a look, then
//! the rest of the pocket round it (`cover::pocket_block`, the shooter's side first, the roof
//! last), at most `LINE_MAX` a hold: a wall on the line alone was walked round (probe
//! 48981222688). In the pocket the hold goes on as before (a meal, the heal) and ends when no
//! shooter is near: with a bow shooter still near it does not end at its longest
//! (`fire_hold::NEAR_MAX_TICKS`), and in a closed pocket at or under the danger line it
//! does not end at all while one is (probe 48981970286: out at 4 health after 6,000 ticks,
//! nothing to eat, dead 45 ticks on). At its end the side away from the shooter is dug open.
//! Over an edge the bot first steps to its cell's middle, so the pocket is one column's.
//!
//! Sealed in, a shooter with no line to the body is not defended from (`unseeing`), and after
//! `AWAY_AFTER_TICKS` with one still near the bot tunnels away under cover (`line_away_step`):
//! the case's skeleton stood by the pocket for 24,000 ticks (probe 48982713469). A hold at or
//! under the danger line with a bow shooter in range closes the pocket with no line broken
//! first, and leaves the same way.
//!
//! Tried on the case and dropped: closing on the lone skeleton when cover fails, at health over
//! the danger line (probe 48980473857: closed on at 11 health from 6.6 off, an arrow 9 ticks
//! later took it to 7, under the line, "shooter fight given up" with 0 swings at 4.3 off). An
//! arrow is 3 to 4 and the walk in costs one: under 13 health (`close_in::lone`'s own line)
//! the close-in ends as a retreat begun nearer the shooter.

use world::World;

use crate::make::SurvivalRules;

/// Ticks after an under-fire defend began within which the same shooter seeing the bot again,
/// in the hold, counts as cover failed: `defend::UNDER_FIRE_TICKS`, the span an arrow keeps the
/// bot under fire.
pub const FAILED_TICKS: u64 = crate::defend::UNDER_FIRE_TICKS;
/// Blocks placed in one hold: the pocket round a body in one column is eight walls and a roof
/// with a support or two; a body over an edge has two columns' walls.
pub const LINE_MAX: u32 = 14;
/// Digs of the way out at most (`heal_pocket`'s): the feet and the head of one side, twice.
pub const EXIT_DIGS: u32 = 4;
/// Ticks a hold waits for the feet to land before a block is clicked: a knock is under half
/// a second in the air.
pub const LINE_WAITS: u32 = 10;

/// What the under-fire row does when cover has failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Broke {
    /// Cover has not failed, or nothing here answers it: the retreat to cover as before.
    No,
    /// The line is being broken: no new defend this tick.
    Wait,
}

/// Whether cover has failed: `last` is the shooter and tick of the last under-fire defend, `fire`
/// the shooter that has a line now.
pub fn failed(last: Option<(i32, u64)>, fire: i32, tick: u64) -> bool {
    last.is_some_and(|(foe, at)| foe == fire && tick.saturating_sub(at) <= FAILED_TICKS)
}

/// The eyes of the live bow shooters within `ranged_radius` of the feet.
fn eyes(w: &World, rules: &SurvivalRules) -> Vec<[f64; 3]> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
                && crate::defend::distance(body.pos, e.pos) <= rules.ranged_radius
        })
        .map(|e| crate::cover::shooter_eye(e.pos))
        .collect()
}

/// The nearest live bow shooter known, at any distance: where the pocket's first wall goes
/// and what its way out points away from.
fn nearest_shooter(w: &World, rules: &SurvivalRules) -> Option<[f64; 3]> {
    let body = w.body?;
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
        })
        .map(|e| (crate::defend::distance(body.pos, e.pos), e.pos))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

/// The side of `feet` the way out is dug on: the sides in order of farthest from `threat`
/// (east, west, south, north with none), never the one nearest it; the first with a clear cell
/// two off at the feet or the head (somewhere to step out to), else the farthest.
pub fn exit_side(w: &World, feet: crate::path::Cell, threat: Option<[f64; 3]>) -> (i32, i32) {
    let mut sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    if let Some(t) = threat {
        let d = |(dx, dz): (i32, i32)| {
            let (x, z) = (
                f64::from(feet.0 + dx) + 0.5 - t[0],
                f64::from(feet.2 + dz) + 0.5 - t[2],
            );
            x * x + z * z
        };
        sides.sort_by(|a, b| d(*b).total_cmp(&d(*a)));
    }
    let tried = if threat.is_some() { 3 } else { 4 };
    let clear = |c: crate::path::Cell| {
        crate::path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2)))
            == crate::path::Class::Clear
    };
    sides
        .into_iter()
        .take(tried)
        .find(|(dx, dz)| {
            let c = (feet.0 + dx * 2, feet.1, feet.2 + dz * 2);
            clear(c) || clear((c.0, c.1 + 1, c.2))
        })
        .unwrap_or(sides[0])
}

/// A body this near its cell's middle on both axes stands in one column (its half width is
/// 0.3): the pocket round it is eight walls and a roof.
pub const CENTRE: f64 = 0.15;
/// Ticks a hold steps toward the middle at most: half a block sneaking is under a second.
pub const CENTRE_TICKS: u32 = 40;

/// A sneaking step toward the middle of the cell the feet are in; `None` once within `CENTRE`.
pub fn to_centre(w: &World) -> Option<physics::Controls> {
    let body = w.body?;
    let feet = crate::path::stand_cell(w, body.pos);
    let (dx, dz) = (
        f64::from(feet.0) + 0.5 - body.pos[0],
        f64::from(feet.2) + 0.5 - body.pos[2],
    );
    (dx.abs() > CENTRE || dz.abs() > CENTRE).then(|| physics::Controls {
        forward: true,
        sneak: true,
        yaw: (-dx).atan2(dz).to_degrees(),
        ..physics::Controls::default()
    })
}

/// Ticks in a closed pocket with a bow shooter still near before the tunnel away:
/// `fire_hold::CLEAR_TICKS`, the span a shooter gone would have ended the hold in.
pub const AWAY_AFTER_TICKS: u64 = crate::fire_hold::CLEAR_TICKS;
/// Blocks the tunnel away runs from the pocket on the plane: half as far again as
/// `ranged_radius` (16), so its end is out of the shooter's range.
pub const AWAY_BLOCKS: f64 = 24.0;
/// Stretches of the tunnel away at most (a stretch is a few steps).
pub const AWAY_TRIES: u32 = 40;

/// A target this near, on the plane, a ground the bot tunnelled away from is refused while it
/// is remembered: `ranged_radius`, at any height. Probes 48984273079 and 48984870499 on the
/// case: up from the tunnel 24 off at 8 health, "walk to log (150, 111, -46)", a tree on the
/// hill over the pocket at (150, 74, -49); beside the pocket again 160 ticks on, the skeleton
/// 3.9 off, dead 130 ticks later.
pub const GROUND_REFUSE: f64 = 16.0;
/// Grounds remembered at most.
pub const GROUND_CAP: usize = 8;

/// Whether `c` is within `GROUND_REFUSE` on the plane of a ground still remembered at `tick`
/// (`shot::SHOT_MEMORY_TICKS`, as a cell an arrow landed in is).
pub fn ground_refuses(
    grounds: &[(crate::path::Cell, u64)],
    c: crate::path::Cell,
    tick: u64,
) -> bool {
    grounds.iter().any(|(at, since)| {
        tick.saturating_sub(*since) < crate::shot::SHOT_MEMORY_TICKS
            && f64::from(at.0 - c.0).hypot(f64::from(at.2 - c.2)) <= GROUND_REFUSE
    })
}

/// The live bow shooters with no line to the body where it stands: in a closed pocket, or in
/// the tunnel away from it, they are not defended from (probe 48982713469 on the case: the
/// skeleton stood within 4 of the pocket and a retreat was begun every 1,200 ticks for 24,000,
/// against its own walls, to food 0 and 1 health).
pub fn unseeing(w: &World, rules: &SurvivalRules) -> Vec<i32> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let mut out: Vec<i32> = w
        .entities
        .iter()
        .filter(|(_, e)| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
                && !crate::cover::seen_body(w, &[crate::cover::shooter_eye(e.pos)], body.pos)
        })
        .map(|(id, _)| *id)
        .collect();
    out.sort_unstable();
    out
}

/// Where the tunnel away ends: `AWAY_BLOCKS` from `feet` straight away from `threat` on the
/// plane (east when it stands on the feet), at the feet's own height: the covered tunnel goes
/// under and comes back up there. Ended 4 under the pocket (probe 48983484627) it was a dead
/// end whose one mouth was the pocket, and the next walk went back up it to the skeleton.
pub fn away_target(feet: crate::path::Cell, threat: [f64; 3]) -> crate::path::Cell {
    let (dx, dz) = (
        f64::from(feet.0) + 0.5 - threat[0],
        f64::from(feet.2) + 0.5 - threat[2],
    );
    let len = dx.hypot(dz);
    let (ux, uz) = if len < 0.01 {
        (1.0, 0.0)
    } else {
        (dx / len, dz / len)
    };
    (
        feet.0 + (ux * AWAY_BLOCKS).round() as i32,
        feet.1,
        feet.2 + (uz * AWAY_BLOCKS).round() as i32,
    )
}

/// What a click of the line's block came to.
enum Click {
    Placed,
    Waits,
    Missing,
}

impl crate::Plan {
    /// Over an edge the body is in two or four columns and its pocket is twice the blocks
    /// (probe 48981970286 on the case: 14 placed and a cell still open, shot through it): it
    /// steps to its cell's middle first. True while it does.
    fn line_centre(&mut self, w: &World, tick: u64) -> bool {
        if self.line_centring >= CENTRE_TICKS {
            return false;
        }
        let Some(c) = to_centre(w) else {
            return false;
        };
        if self.line_centring == 0 {
            self.note(
                tick,
                "line broken: to the cell's middle".to_owned(),
                format!(
                    "the body at {:?} is over an edge: one column's pocket, not two",
                    w.body.map(|b| b.pos)
                ),
            );
        }
        self.line_centring += 1;
        self.line_move = Some(c);
        self.retry_at = tick + 1;
        true
    }

    /// One held block into `cell`, one click a look: the hand, the click, the note.
    fn line_place(
        &mut self,
        w: &World,
        tick: u64,
        item: data::ItemKind,
        (cell, click, face): (crate::path::Cell, crate::path::Cell, i8),
        why: String,
    ) -> Click {
        self.retry_at = tick + 1;
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
            return Click::Waits;
        }
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                self.shelter_at = tick + crate::SHELTER_EVERY_TICKS;
                self.line_blocks += 1;
                self.line_breaks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("line broken: block {} at {cell:?}", self.line_blocks),
                    format!(
                        "{why}; health {:?}; on {click:?} face {face}; {} in the run",
                        w.player.health, self.line_breaks
                    ),
                );
                Click::Placed
            }
            crate::hold::Hold::Act(a) => {
                self.acts.push(a);
                Click::Waits
            }
            crate::hold::Hold::Wait => Click::Waits,
            crate::hold::Hold::Missing => Click::Missing,
        }
    }

    /// In the hold, once the line was broken: the pocket round the body is closed (the cells
    /// beside the feet and the head, the shooter's side first, then the roof), whether or not
    /// the shooter has a line this tick. Probe 48981222688 on the case: four blocks stopped the
    /// line, the skeleton walked round them to 2.8 off in 180 ticks and shot past them.
    pub(crate) fn line_close_step(&mut self, w: &World, rules: &SurvivalRules, tick: u64) {
        if self.line_closed || tick < self.shelter_at {
            return;
        }
        let Some(body) = w.body else {
            return;
        };
        // With no block in yet: only at or under the danger line with a bow shooter in range
        // (probe 48983484627: a second hold out of its sight at 1 health, 6,000 ticks, out
        // into the same skeleton and dead).
        let hurt_near = w.player.health.is_some_and(|h| h <= rules.danger_health)
            && nearest_shooter(w, rules)
                .is_some_and(|t| crate::defend::distance(body.pos, t) <= rules.ranged_radius);
        if self.line_blocks == 0 && !hurt_near {
            return;
        }
        if !body.on_ground || self.line_centre(w, tick) {
            return;
        }
        let Some(spot) = crate::cover::pocket_block(w, body.pos, nearest_shooter(w, rules)) else {
            self.line_closed = true;
            self.line_closed_at = tick;
            self.note(
                tick,
                "line broken: pocket closed".to_owned(),
                format!(
                    "{} blocks this hold; health {:?}, food {:?}",
                    self.line_blocks, w.player.health, w.player.food
                ),
            );
            return;
        };
        let item = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0);
        let Some(item) = item.filter(|_| self.line_blocks < LINE_MAX) else {
            if !self.line_refused_noted {
                self.line_refused_noted = true;
                self.note(
                    tick,
                    "line not broken: pocket left open".to_owned(),
                    format!(
                        "{} blocks placed this hold (most {LINE_MAX}), a block held: {}; next {:?}",
                        self.line_blocks,
                        item.is_some(),
                        spot.0
                    ),
                );
            }
            return;
        };
        let _ = self.line_place(w, tick, item, spot, "closing the pocket".to_owned());
    }

    /// Sealed in with a bow shooter still near after `AWAY_AFTER_TICKS`: the bot cannot heal
    /// there with nothing to eat and the shooter does not leave (the case's stood 24,000
    /// ticks), so it tunnels away under cover (`tunnel_toward_covered`) to `away_target`, a
    /// stretch each time the planner looks, until no bow shooter is in range.
    pub(crate) fn line_away_step(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        if self.fire_hold.is_none()
            || !self.line_closed
            || self.line_away_over
            || tick < self.line_closed_at + AWAY_AFTER_TICKS
        {
            return None;
        }
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let feet = crate::path::stand_cell(w, body.pos);
        let threat = nearest_shooter(w, &rules)
            .filter(|t| crate::defend::distance(body.pos, *t) <= rules.ranged_radius);
        let target = match (self.line_away, threat) {
            (Some(t), _) => t,
            // None near: the hold ends by itself.
            (None, None) => return None,
            (None, Some(threat)) => {
                // No pickaxe: the tunnel is dug by hand, a block in seconds, with the shooter outside
                // the pocket (cases/168-arrow-stairs on main b363550c merged: the stairs sat at step 0
                // for 560 ticks, the skeleton 1.9 off, then stepped out on its side and the bot died at
                // 3 health). The pocket is kept: the sealed hold has no longest, and it ends when no
                // shooter is near.
                if !crate::holds_pickaxe(w) {
                    self.line_away_over = true;
                    self.note(
                        tick,
                        "line not broken: no tunnel away, no pickaxe".to_owned(),
                        format!(
                            "a tunnel by hand is too slow beside a shooter; the pocket is kept (health \
                             {:?}, food {:?})",
                            w.player.health, w.player.food
                        ),
                    );
                    return None;
                }
                let t = away_target(feet, threat);
                self.line_away = Some(t);
                // The pocket and where the shooter stands are refused ground for the targets
                // that follow (`ground_refuses`).
                for at in [feet, crate::path::feet_cell(threat)] {
                    if self.line_grounds.len() >= GROUND_CAP {
                        self.line_grounds.remove(0);
                    }
                    self.line_grounds.push((at, tick));
                }
                self.line_aways += 1;
                self.note(
                    tick,
                    format!("line broken: tunnel away toward {t:?}"),
                    format!(
                        "sealed in {} ticks with a bow shooter still within {}; health {:?}, \
                         food {:?}; {} in the run",
                        tick.saturating_sub(self.line_closed_at),
                        rules.ranged_radius,
                        w.player.health,
                        w.player.food,
                        self.line_aways
                    ),
                );
                t
            }
        };
        let left = (feet.0 - target.0).abs() + (feet.2 - target.2).abs();
        if left <= 3 || self.line_away_tries >= AWAY_TRIES {
            self.line_away_over = true;
            self.line_closed = false;
            self.note(
                tick,
                "line broken: away".to_owned(),
                format!(
                    "at {feet:?}, {left} from the tunnel's end after {} stretches; a bow shooter \
                     in range: {}",
                    self.line_away_tries,
                    threat.is_some()
                ),
            );
            return None;
        }
        self.line_away_tries += 1;
        let task = self.tunnel_toward_covered(
            w,
            target,
            (
                "away from the shooter",
                "sealed in with a bow shooter still near",
            ),
            tick,
        );
        if task.is_none() {
            self.line_away_over = true;
            self.note(
                tick,
                "line not broken: no tunnel away".to_owned(),
                format!("toward {target:?} from {feet:?}; the pocket is kept"),
            );
        }
        task
    }

    /// The hold over with a line broken in it: the way out is dug on `exit_side`.
    pub(crate) fn line_exit_begin(&mut self, w: &World, rules: &SurvivalRules, tick: u64) {
        if !self.line_closed {
            return;
        }
        let Some(body) = w.body else {
            return;
        };
        let feet = crate::path::stand_cell(w, body.pos);
        let threat = nearest_shooter(w, rules);
        let side = exit_side(w, feet, threat);
        self.line_exit = Some(side);
        self.line_exit_digs = 0;
        self.note(
            tick,
            format!("line broken: out by {side:?}"),
            format!(
                "the hold is over with {} blocks placed; nearest bow shooter {threat:?}; feet {feet:?}",
                self.line_blocks
            ),
        );
    }

    /// The way out's next dig, with no task in hand: the wall cell at the feet, then the head.
    pub(crate) fn line_exit_step(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let side = self.line_exit?;
        let body = w.body?;
        let feet = crate::path::stand_cell(w, body.pos);
        let shut = [0, 1]
            .into_iter()
            .map(|dy| (feet.0 + side.0, feet.1 + dy, feet.2 + side.1))
            .find(|c| {
                crate::path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2)))
                    == crate::path::Class::Solid
            });
        match shut {
            Some(c) if self.line_exit_digs < EXIT_DIGS => {
                self.line_exit_digs += 1;
                self.note(
                    tick,
                    format!("line broken: opened at {c:?}"),
                    format!("dig {} of the way out", self.line_exit_digs),
                );
                Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)))
            }
            Some(_) | None => {
                self.line_exit = None;
                None
            }
        }
    }

    /// Called by the under-fire row before it begins another retreat to cover. `idle`: no task
    /// is in hand (the hold after the last retreat).
    pub(crate) fn cover_failed_step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        idle: bool,
        tick: u64,
    ) -> Broke {
        let Some(fire) = crate::defend::under_fire(w, rules) else {
            return Broke::No;
        };
        // Once a block is in, the shooter seeing the bot again is answered here for the whole
        // hold (the case's skeleton came round the wall 250 ticks after the retreat).
        if !idle
            || self.fire_hold.is_none()
            || !(self.line_blocks > 0 || failed(self.fire_last, fire.0, tick))
        {
            return Broke::No;
        }
        let Some(body) = w.body else {
            return Broke::No;
        };
        // In the air (an arrow's knock): the block is clicked from the ground, a tick on.
        if !body.on_ground && self.line_waits < LINE_WAITS {
            self.line_waits += 1;
            self.retry_at = tick + 1;
            return Broke::Wait;
        }
        // A block just placed: its update is a tick or two away; the line is read again then.
        if tick < self.shelter_at {
            self.retry_at = self.shelter_at;
            return Broke::Wait;
        }
        let item = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0);
        if body.on_ground && item.is_some() && self.line_centre(w, tick) {
            return Broke::Wait;
        }
        let spot = if body.on_ground && self.line_blocks < LINE_MAX {
            crate::cover::shelter_block(w, &eyes(w, rules), body.pos)
                .or_else(|| crate::cover::pocket_block(w, body.pos, nearest_shooter(w, rules)))
        } else {
            None
        };
        if let (Some(item), Some(spot)) = (item, spot) {
            let why = format!(
                "cover failed: {:?} {} sees the bot again {:.1} off in the hold",
                fire.1, fire.0, fire.2
            );
            match self.line_place(w, tick, item, spot, why) {
                Click::Placed | Click::Waits => return Broke::Wait,
                Click::Missing => {}
            }
        }
        // No block, no cell to put one in, or the hold's blocks spent: said once a hold, and
        // the retreat to cover as before.
        if !self.line_refused_noted {
            self.line_refused_noted = true;
            let why = if item.is_none() {
                "no block held"
            } else if !body.on_ground {
                "not on the ground"
            } else if self.line_blocks >= LINE_MAX {
                "the hold's blocks are spent"
            } else {
                "no cell on the line can be clicked"
            };
            self.note(
                tick,
                format!("line not broken: {why}"),
                format!(
                    "cover failed against {:?} {} {:.1} off; {} blocks placed this hold; \
                     health {:?}",
                    fire.1, fire.0, fire.2, self.line_blocks, w.player.health
                ),
            );
        }
        Broke::No
    }
}
