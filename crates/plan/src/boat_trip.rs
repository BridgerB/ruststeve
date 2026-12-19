//! Across water by boat (issue 73b, docs/problems/boats.md): a held boat put on the water from the
//! shore, boarded, paddled along a bearing to the far side, left there, broken and picked up again,
//! so it stays in the kit.
//!
//! - **Shore**: a walk to the last land cell before the water on the bearing.
//! - **Place**: the boat held, the look on a water surface cell within `PLACE_REACH`, one use
//!   (`BoatItem.use` raytraces with fluids); a boat seen added near is the one placed.
//! - **Board**: one interact on it; boarded once the world rides it (`World::riding`).
//! - **Paddle**: forward, the left or right key while the hull's yaw is more than `STEER_DEG` off
//!   the bearing to the far point. Progress invariant: the distance to the far point falls
//!   `PROGRESS_BLOCKS` in `PROGRESS_TICKS`, else the boat is left where it is. Arrived when the hull
//!   is pressed against something with land ahead, or within `ARRIVE` of the far point.
//! - **Leave**: shift until the server ends the ride. **Break**: a blow every `BLOW_EVERY` ticks
//!   until the boat is gone. **Collect**: a walk onto its item.
//!
//! Every phase change writes a ledger note ("boat: ...").

use data::ItemKind;
use physics::Controls;
use world::{Act, World};

use crate::path::{Cell, Goal};
use crate::walk::{Arrive, TaskStatus, Walk, look_at, yaw_to};

/// Blocks from the eye to the water point a boat is placed at: the 4.5 reach less a margin.
pub const PLACE_REACH: f64 = 4.0;
/// Ticks a placed boat is waited for, and boarding answered, before trying again.
pub const ANSWER_TICKS: u64 = 40;
/// Tries at placing and at boarding before the trip fails.
pub const MAX_TRIES: u32 = 3;
/// Degrees the hull may point off the bearing before a turn key is held.
pub const STEER_DEG: f64 = 6.0;
/// Off by more than this, the hull turns in place (no forward key).
pub const TURN_ONLY_DEG: f64 = 60.0;
/// The progress invariant: blocks nearer the far point in so many ticks (a boat makes 0.4 a tick).
pub const PROGRESS_BLOCKS: f64 = 4.0;
pub const PROGRESS_TICKS: u64 = 100;
/// Blocks from the far point that count as there.
pub const ARRIVE: f64 = 3.0;
/// Ticks the hull presses against something before the far shore counts as reached.
pub const AGROUND_TICKS: u32 = 3;
/// Ticks the shift key is held for the ride to end before the trip gives up on it.
pub const LEAVE_TICKS: u64 = 40;
/// Ticks between blows on the boat (a fist's full charge is 5), and the most spent breaking it.
pub const BLOW_EVERY: u64 = 6;
pub const BREAK_TICKS: u64 = 300;
/// Ticks spent walking onto the boat's item.
pub const COLLECT_TICKS: u64 = 200;
/// A sprint on flat ground in blocks a tick: 5.612 blocks a second (the wiki's sprint speed,
/// `Player` movement speed 0.1 x 1.3 with ground friction), the bar a boat must beat (issue 73).
pub const SPRINT_PER_TICK: f64 = 0.2806;
/// Blocks from the feet a boat entity or its item is looked for.
pub const NEAR: f64 = 6.0;

/// Where the trip is.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Shore(Box<Walk>),
    Place {
        tries: u32,
        used: Option<u64>,
        /// The tick the look at the water was first sent: the use goes a tick later.
        aimed: Option<u64>,
    },
    Board {
        tries: u32,
        boat: i32,
        sent: Option<u64>,
    },
    Paddle {
        aground: u32,
    },
    Leave {
        from: u64,
    },
    Break {
        boat: i32,
        from: u64,
    },
    Collect {
        walk: Box<Walk>,
        from: u64,
    },
}

/// Why a trip ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum End {
    /// Across, the boat picked up again.
    Across,
    /// Across, the boat not picked up.
    AcrossNoBoat,
    /// The shore never reached, the boat never placed or never boarded.
    NoStart,
    /// Afloat with no progress: left where it stopped.
    Stalled,
    /// The ride ended by the server (the boat broken or sunk).
    Thrown,
}

/// A boat trip.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Trip {
    /// The water surface cell the boat goes on, and the far point it is paddled to.
    pub water: Cell,
    pub far: Cell,
    pub phase: Phase,
    pub began: u64,
    /// The progress invariant's state: the nearest to the far point and when.
    pub best: f64,
    pub best_at: u64,
    /// The boat ridden, once boarded.
    pub boat: Option<i32>,
    pub end: Option<End>,
    /// Issue 73c: the tick and the feet when boarded, for the speed afloat in the ashore note.
    #[serde(default)]
    pub afloat: Option<(u64, [f64; 3])>,
    /// An open-water trip (no far shore seen at its start): the far point is moved on while afloat.
    #[serde(default)]
    pub open: Option<Open>,
    /// Notes for the planner's ledger, taken each tick.
    pub said: Vec<(String, String)>,
    pub acts: Vec<Act>,
}

/// An open-water trip's aim: the point on the plane it heads for, the bearing held once within
/// `OPEN_AIM_NEAR` of it (the boat goes on to land past the aim), and the blocks of far points
/// it may still add.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Open {
    pub aim: [f64; 2],
    pub deg: f64,
    pub left: f64,
}

/// Blocks from the far point within which an open-water trip looks for the next one.
pub const OPEN_EXTEND: f64 = 24.0;
/// Blocks from the aim within which the bearing is held as it is.
pub const OPEN_AIM_NEAR: f64 = 64.0;
/// Degrees the bearing to the aim may differ from the one held and still be taken.
pub const OPEN_TURN_MAX: f64 = 60.0;
/// A next far point is taken only this much past the one held.
pub const OPEN_STEP_MIN: f64 = 8.0;
/// Open-water trips an overland may begin.
pub const OPEN_TRIPS_MAX: u32 = 12;

fn centre((x, y, z): Cell) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// Issue 73: no solid block where a hull put on `cell` would stand. `BoatItem.use` refuses a
/// boat whose box collides (`noCollision`): the hull is 1.375 wide (0.19 into each neighbour,
/// diagonals too) and stands from the surface (0.89 up the cell) 0.5625 high, into the cell over
/// it. On the dev-boat race 47066508991, 3 of 8 trips ended `NoStart` ("no boat seen after 3
/// uses") on the first water cell beside a bank.
pub fn hull_clear(w: &World, (x, y, z): Cell) -> bool {
    (-1..=1)
        .all(|dx| (-1..=1).all(|dz| (0..=1).all(|dy| w.solid(x + dx, y + dy, z + dz).is_none())))
}

/// Where the boat is put: the first water cell with air over it from `water` toward `far` (up to
/// `PLACE_STEPS` on) whose hull is clear and whose surface is within `PLACE_REACH` of the eye;
/// none, `water` itself.
pub fn place_cell(w: &World, water: Cell, far: Cell, eye: [f64; 3]) -> Cell {
    let (dx, dz) = (f64::from(far.0 - water.0), f64::from(far.2 - water.2));
    let len = dx.hypot(dz).max(1.0);
    let mut cells = crate::path::Cells::new(w);
    (0..=PLACE_STEPS)
        .map(|k| {
            let k = f64::from(k);
            (
                water.0 + (k * dx / len).round() as i32,
                water.1,
                water.2 + (k * dz / len).round() as i32,
            )
        })
        .find(|c| {
            let point = [
                f64::from(c.0) + 0.5,
                f64::from(c.1) + 0.85,
                f64::from(c.2) + 0.5,
            ];
            let reach = (0..3)
                .map(|i| (eye[i] - point[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            reach <= PLACE_REACH
                && cells.at(*c) == crate::path::Class::Water
                && cells.at((c.0, c.1 + 1, c.2)) == crate::path::Class::Clear
                && hull_clear(w, *c)
        })
        .unwrap_or(water)
}

/// `place_cell`, then any water cell within `PLACE_STEPS` of `water` on the plane with a clear
/// hull in the eye's reach, the nearest to the eye first: a bank that runs along the bearing has
/// none on the line (race 50537557087 lanes 0 and 1: 35 trips "no boat seen after 3 uses" on the
/// first water cell).
pub fn place_cell_wide(w: &World, water: Cell, far: Cell, eye: [f64; 3]) -> Cell {
    let on_line = place_cell(w, water, far, eye);
    if on_line != water || hull_clear(w, water) {
        return on_line;
    }
    let mut cells = crate::path::Cells::new(w);
    let reach = |c: &Cell| {
        let point = [
            f64::from(c.0) + 0.5,
            f64::from(c.1) + 0.85,
            f64::from(c.2) + 0.5,
        ];
        (0..3)
            .map(|i| (eye[i] - point[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let mut best: Option<(f64, Cell)> = None;
    for dx in -PLACE_STEPS..=PLACE_STEPS {
        for dz in -PLACE_STEPS..=PLACE_STEPS {
            let c = (water.0 + dx, water.1, water.2 + dz);
            let r = reach(&c);
            if r <= PLACE_REACH
                && best.is_none_or(|(b, _)| r < b)
                && cells.at(c) == crate::path::Class::Water
                && cells.at((c.0, c.1 + 1, c.2)) == crate::path::Class::Clear
                && hull_clear(w, c)
            {
                best = Some((r, c));
            }
        }
    }
    best.map_or(water, |(_, c)| c)
}

/// Cells on from the first water cell tried for a clear hull: within `PLACE_REACH` 4 of an eye
/// at the bank, three on is the most a look can reach.
pub const PLACE_STEPS: i32 = 3;

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Degrees from `a` to `b`, in -180..180.
fn turn(a: f64, b: f64) -> f64 {
    (b - a + 540.0).rem_euclid(360.0) - 180.0
}

/// A boat item held anywhere in the inventory.
pub fn boat_held(w: &World) -> Option<ItemKind> {
    boat_items()
        .iter()
        .copied()
        .find(|k| crate::craft::count(w, *k) > 0)
}

/// Every boat item with paddles and one seat (not a raft, not a chest boat), from the registry.
pub fn boat_items() -> Vec<ItemKind> {
    data::generated::items::ITEM_NAMES
        .iter()
        .filter(|n| n.ends_with("_boat") && !n.ends_with("_chest_boat"))
        .filter_map(|n| ItemKind::from_name(n))
        .collect()
}

/// The nearest boat entity to `pos` within `NEAR` (one already afloat there is boarded as well
/// as one just placed).
fn boat_near(w: &World, pos: [f64; 3]) -> Option<i32> {
    w.entities
        .iter()
        .filter(|(_, e)| world::is_boat(e.kind) && !e.dead)
        .map(|(id, e)| (flat(e.pos, pos), *id))
        .filter(|(d, _)| *d <= NEAR)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// A boat's dropped item near `pos`.
fn boat_item_near(w: &World, pos: [f64; 3]) -> Option<[f64; 3]> {
    let items = boat_items();
    w.entities
        .values()
        .filter(|e| e.kind == data::EntityKind::Item)
        .filter(|e| e.item().is_some_and(|(k, _)| items.contains(&k)))
        .map(|e| e.pos)
        .filter(|p| flat(*p, pos) <= NEAR)
        .min_by(|a, b| flat(*a, pos).total_cmp(&flat(*b, pos)))
}

impl Trip {
    /// A trip from `shore` (the land cell before the water) over `water` (the first surface cell)
    /// to `far`.
    pub fn new(shore: Cell, water: Cell, far: Cell, tick: u64) -> Self {
        let walk = Walk::new(
            shore,
            Goal::Near {
                pos: shore,
                range: 1.0,
            },
            Arrive::Goal,
            tick,
        );
        Self {
            water,
            far,
            phase: Phase::Shore(Box::new(walk)),
            began: tick,
            best: f64::MAX,
            best_at: tick,
            boat: None,
            end: None,
            afloat: None,
            open: None,
            said: Vec::new(),
            acts: Vec::new(),
        }
    }

    /// A trip over open water: as `new`, with `far` the last water seen on the bearing `deg`
    /// toward `aim`; the far point moves on while afloat, for `left` blocks at most.
    pub fn new_open(
        shore: Cell,
        water: Cell,
        far: Cell,
        aim: [f64; 2],
        deg: f64,
        left: f64,
        tick: u64,
    ) -> Self {
        let mut t = Self::new(shore, water, far, tick);
        t.open = Some(Open { aim, deg, left });
        t
    }

    fn say(&mut self, what: String, why: String) {
        self.said.push((what, why));
    }

    fn finish(&mut self, end: End, why: String) -> (Controls, TaskStatus) {
        self.end = Some(end);
        self.say(format!("boat: trip ended {end:?}"), why);
        let status = match end {
            End::Across | End::AcrossNoBoat => TaskStatus::Done,
            End::NoStart | End::Stalled | End::Thrown => {
                TaskStatus::Failed(crate::walk::Failure::NoProgress)
            }
        };
        (Controls::default(), status)
    }

    /// The acts and notes this tick left, for the planner to send and write.
    pub fn take_out(&mut self) -> (Vec<Act>, Vec<(String, String)>) {
        (
            std::mem::take(&mut self.acts),
            std::mem::take(&mut self.said),
        )
    }

    /// One tick of the trip.
    pub fn step(&mut self, w: &World, tick: u64) -> (Controls, TaskStatus) {
        let Some(body) = w.body else {
            return (Controls::default(), TaskStatus::Running);
        };
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let phase = self.phase.clone();
        match phase {
            Phase::Shore(mut walk) => {
                let (c, status) = walk.step(w, tick);
                let (acts, said) = walk.take_out();
                self.acts.extend(acts);
                self.said.extend(said);
                match status {
                    TaskStatus::Running => {
                        self.phase = Phase::Shore(walk);
                        (c, TaskStatus::Running)
                    }
                    TaskStatus::Done => {
                        let first = self.water;
                        self.water = if self.open.is_some() {
                            place_cell_wide(w, first, self.far, eye)
                        } else {
                            place_cell(w, first, self.far, eye)
                        };
                        self.say(
                            format!("boat: at the shore, water at {:?}", self.water),
                            format!(
                                "far side {:?}; {}",
                                self.far,
                                if self.water == first {
                                    "the first water cell".to_owned()
                                } else {
                                    format!("hull clear, past the first {first:?}")
                                }
                            ),
                        );
                        self.phase = Phase::Place {
                            tries: 0,
                            used: None,
                            aimed: None,
                        };
                        (Controls::default(), TaskStatus::Running)
                    }
                    TaskStatus::Failed(f) => {
                        self.finish(End::NoStart, format!("the walk to the shore: {f:?}"))
                    }
                }
            }
            Phase::Place { tries, used, aimed } => {
                let point = [
                    f64::from(self.water.0) + 0.5,
                    f64::from(self.water.1) + 0.85,
                    f64::from(self.water.2) + 0.5,
                ];
                let (yaw, pitch) = look_at(eye, point);
                let look = Controls {
                    yaw,
                    pitch: Some(pitch),
                    ..Controls::default()
                };
                if let Some(boat) = boat_near(w, centre(self.water)) {
                    self.say(
                        format!("boat: placed, entity {boat}"),
                        format!("on the water at {:?}", self.water),
                    );
                    self.phase = Phase::Board {
                        tries: 0,
                        boat,
                        sent: None,
                    };
                    return (look, TaskStatus::Running);
                }
                if eye
                    .iter()
                    .zip(point)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>()
                    .sqrt()
                    > PLACE_REACH
                {
                    return self.finish(End::NoStart, "the water is out of reach".to_owned());
                }
                match used {
                    Some(at) if tick.saturating_sub(at) < ANSWER_TICKS => {
                        (look, TaskStatus::Running)
                    }
                    _ if tries >= MAX_TRIES => {
                        self.finish(End::NoStart, format!("no boat seen after {tries} uses"))
                    }
                    _ => match crate::hold::toward_where(w, &|k, _| boat_items().contains(&k)) {
                        crate::hold::Hold::Act(a) => {
                            self.acts.push(a);
                            (look, TaskStatus::Running)
                        }
                        crate::hold::Hold::Wait => (look, TaskStatus::Running),
                        crate::hold::Hold::Missing => {
                            self.finish(End::NoStart, "no boat held".to_owned())
                        }
                        crate::hold::Hold::Held => {
                            // The look is set this tick and the use goes on the next: the use is
                            // aimed along the look the server holds.
                            if aimed.is_none_or(|a| a >= tick) {
                                self.phase = Phase::Place {
                                    tries,
                                    used,
                                    aimed: Some(aimed.unwrap_or(tick)),
                                };
                                return (look, TaskStatus::Running);
                            }
                            self.acts.push(Act::UseItem);
                            self.say(
                                format!("boat: use {}", tries + 1),
                                format!("aimed at {point:?}"),
                            );
                            self.phase = Phase::Place {
                                tries: tries + 1,
                                used: Some(tick),
                                aimed: None,
                            };
                            (look, TaskStatus::Running)
                        }
                    },
                }
            }
            Phase::Board { tries, boat, sent } => {
                if w.riding.is_some_and(|r| r.vehicle == boat) {
                    self.boat = Some(boat);
                    self.best = flat(body.pos, centre(self.far));
                    self.best_at = tick;
                    self.afloat = Some((tick, body.pos));
                    self.say(
                        format!("boat: boarded {boat}"),
                        format!("paddling to {:?}", self.far),
                    );
                    self.phase = Phase::Paddle { aground: 0 };
                    return (Controls::default(), TaskStatus::Running);
                }
                if !w.entities.contains_key(&boat) {
                    return self.finish(End::NoStart, format!("boat {boat} gone before boarding"));
                }
                match sent {
                    Some(at) if tick.saturating_sub(at) < ANSWER_TICKS => {
                        (Controls::default(), TaskStatus::Running)
                    }
                    _ if tries >= MAX_TRIES => {
                        self.finish(End::NoStart, format!("not boarded after {tries} tries"))
                    }
                    _ => {
                        self.acts.push(Act::Interact { entity: boat });
                        self.phase = Phase::Board {
                            tries: tries + 1,
                            boat,
                            sent: Some(tick),
                        };
                        (Controls::default(), TaskStatus::Running)
                    }
                }
            }
            Phase::Paddle { aground } => self.paddle(w, body.pos, aground, tick),
            Phase::Leave { from } => {
                if w.riding.is_none() {
                    let Some(boat) = self.boat else {
                        return self.finish(End::AcrossNoBoat, "no boat to break".to_owned());
                    };
                    self.say(
                        "boat: left the boat".to_owned(),
                        format!("at {:?}", path_cell(body.pos)),
                    );
                    self.phase = Phase::Break { boat, from: tick };
                    return (Controls::default(), TaskStatus::Running);
                }
                if tick.saturating_sub(from) > LEAVE_TICKS {
                    return self.finish(End::Thrown, "the ride never ended".to_owned());
                }
                (
                    Controls {
                        sneak: true,
                        ..Controls::default()
                    },
                    TaskStatus::Running,
                )
            }
            Phase::Break { boat, from } => {
                let Some(e) = w.entities.get(&boat) else {
                    let walk = Walk::new(
                        path_cell(body.pos),
                        Goal::Near {
                            pos: path_cell(body.pos),
                            range: 0.5,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    self.say(
                        "boat: broken".to_owned(),
                        "walking onto its item".to_owned(),
                    );
                    self.phase = Phase::Collect {
                        walk: Box::new(walk),
                        from: tick,
                    };
                    return (Controls::default(), TaskStatus::Running);
                };
                if tick.saturating_sub(from) > BREAK_TICKS {
                    return self.finish(End::AcrossNoBoat, "the boat never broke".to_owned());
                }
                let middle = [e.pos[0], e.pos[1] + physics::boat::HEIGHT / 2.0, e.pos[2]];
                let (yaw, pitch) = look_at(eye, middle);
                if tick.saturating_sub(from).is_multiple_of(BLOW_EVERY) {
                    self.acts.push(Act::Attack { entity: boat });
                    self.acts.push(Act::Swing);
                }
                (
                    Controls {
                        yaw,
                        pitch: Some(pitch),
                        ..Controls::default()
                    },
                    TaskStatus::Running,
                )
            }
            Phase::Collect { mut walk, from } => {
                let before = self.boat.is_some();
                if before && boat_held(w).is_some() {
                    return self.finish(End::Across, "the boat picked up".to_owned());
                }
                if tick.saturating_sub(from) > COLLECT_TICKS {
                    return self.finish(End::AcrossNoBoat, "its item never picked up".to_owned());
                }
                if let Some(p) = boat_item_near(w, body.pos) {
                    let c = path_cell(p);
                    if walk.target != c {
                        *walk = Walk::new(c, Goal::Near { pos: c, range: 0.5 }, Arrive::Goal, tick);
                    }
                }
                let (c, _) = walk.step(w, tick);
                let (acts, said) = walk.take_out();
                self.acts.extend(acts);
                self.said.extend(said);
                self.phase = Phase::Collect { walk, from };
                (c, TaskStatus::Running)
            }
        }
    }

    fn paddle(
        &mut self,
        w: &World,
        pos: [f64; 3],
        aground: u32,
        tick: u64,
    ) -> (Controls, TaskStatus) {
        let Some(riding) = w.riding else {
            return self.finish(End::Thrown, "the ride ended afloat".to_owned());
        };
        let hull = riding.boat;
        // Open water: near the far point the next one is looked for on the bearing, land or the
        // last water seen.
        if let Some(mut o) = self.open
            && flat(pos, centre(self.far)) <= OPEN_EXTEND
        {
            let d = flat(pos, centre(self.far));
            let here = [pos[0], pos[2]];
            // Toward the aim while it is ahead; once it is near or passed (the bearing to it
            // turned more than OPEN_TURN_MAX), straight on to land: race 50537557087 lanes 2 and 3
            // paddled 128 out, past the aim, and back to the bank they left, nine times.
            if (o.aim[0] - here[0]).hypot(o.aim[1] - here[1]) > OPEN_AIM_NEAR {
                let to = crate::overland::bearing(here, o.aim);
                if turn(o.deg, to).abs() <= OPEN_TURN_MAX {
                    o.deg = to;
                }
            }
            let cell = path_cell(pos);
            let next = open_far(w, (cell.0, self.water.1, cell.2), o.deg, CROSS_REACH);
            match next {
                Some((c, land))
                    if land || (o.left > 0.0 && flat(pos, centre(c)) >= d + OPEN_STEP_MIN) =>
                {
                    let to = flat(pos, centre(c));
                    o.left -= (to - d).max(0.0);
                    self.say(
                        format!("boat: open water, on to {c:?}"),
                        format!(
                            "{} on the bearing {:.0}, {to:.0} off; {:.0} blocks left to the trip",
                            if land {
                                "land seen"
                            } else {
                                "water as far as seen"
                            },
                            o.deg,
                            o.left
                        ),
                    );
                    self.far = c;
                    self.best = to;
                    self.best_at = tick;
                    self.open = (!land).then_some(o);
                }
                Some(_) | None => self.open = Some(o),
            }
        }
        let far = centre(self.far);
        let d = flat(pos, far);
        if d < self.best - PROGRESS_BLOCKS {
            self.best = d;
            self.best_at = tick;
        }
        let aground = if hull.horizontal_collision {
            aground + 1
        } else {
            0
        };
        let leave = if d <= ARRIVE {
            Some("at the far point".to_owned())
        } else if aground >= AGROUND_TICKS {
            Some(format!(
                "the hull against the bank, {d:.0} from the far point"
            ))
        } else if tick.saturating_sub(self.best_at) > PROGRESS_TICKS {
            Some(format!(
                "no progress in {PROGRESS_TICKS} ticks, {d:.0} to go"
            ))
        } else {
            None
        };
        if let Some(why) = leave {
            let (from, start) = self.afloat.unwrap_or((tick, pos));
            let ticks = tick.saturating_sub(from);
            let blocks = flat(start, pos);
            self.say(
                format!("boat: ashore at {:?}", path_cell(pos)),
                format!(
                    "{why}; afloat {ticks} ticks over {blocks:.1} blocks, {:.3} a tick (a sprint {SPRINT_PER_TICK})",
                    blocks / ticks.max(1) as f64
                ),
            );
            self.phase = Phase::Leave { from: tick };
            return (Controls::default(), TaskStatus::Running);
        }
        self.phase = Phase::Paddle { aground };
        let off = turn(f64::from(hull.yaw), yaw_to(hull.pos, far));
        (
            Controls {
                forward: off.abs() <= TURN_ONLY_DEG,
                left: off < -STEER_DEG,
                right: off > STEER_DEG,
                yaw: yaw_to(hull.pos, far),
                ..Controls::default()
            },
            TaskStatus::Running,
        )
    }
}

fn path_cell(p: [f64; 3]) -> Cell {
    crate::path::feet_cell(p)
}

/// Blocks a crossing is looked for along the bearing: about the loaded view (8 chunks).
pub const CROSS_REACH: i32 = 128;

/// A crossing on a bearing: the last land before the water, the first water surface cell, and
/// the first land after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub shore: Cell,
    pub water: Cell,
    pub far: Cell,
}

/// The water surface in a column near `near_y`: the top water block under open air. Only a face
/// to the sky is read (no X-ray).
fn surface_water(w: &World, x: i32, z: i32, near_y: i32) -> Option<Cell> {
    (near_y - 16..=near_y + 8).rev().find_map(|y| {
        let k = w.block_at(world::BlockPos::new(x, y, z))?;
        let above = w.block_at(world::BlockPos::new(x, y + 1, z))?;
        (k == data::BlockKind::Water && above == data::BlockKind::Air).then_some((x, y, z))
    })
}

/// The crossing on bearing `deg` (+x 0, +z 90, as `overland::bearing`) from `feet`, in 1-block
/// steps out to `reach`: `None` unless land is seen before the water and after it, with the water
/// surface known where the boat goes on. Pure over the world.
pub fn crossing(w: &World, feet: Cell, deg: f64, reach: i32) -> Option<Crossing> {
    crossing_wide(w, feet, deg, reach, 0)
}

/// `crossing` over water at least `min` steps wide (config/goals.toml `[boats] cross_min`):
/// narrower water on the bearing is no crossing and the look goes on past it, its far bank the
/// shore of the next. Race 50423846116's rs-l00-b02 took a boat 30 times and more over one water
/// cell at (356, 62, -27) with an ocean beyond the land after it ("afloat 1 ticks over 0.0
/// blocks", each trip "Across"). 0 takes any width, as `crossing`.
pub fn crossing_wide(w: &World, feet: Cell, deg: f64, reach: i32, min: i32) -> Option<Crossing> {
    let r = deg.to_radians();
    let (ux, uz) = (r.cos(), r.sin());
    let at = |d: i32| {
        let x = feet.0 + (ux * f64::from(d)).round() as i32;
        let z = feet.2 + (uz * f64::from(d)).round() as i32;
        (x, z)
    };
    let mut shore = None;
    let mut water: Option<(Cell, i32)> = None;
    for d in 0..=reach {
        let (x, z) = at(d);
        match crate::overland::top(w, x, z, feet.1) {
            Some(crate::overland::Top::Land(c)) => match water {
                None => shore = Some(c),
                Some((_, from)) if d - from < min => {
                    water = None;
                    shore = Some(c);
                }
                Some((water, _)) => {
                    return Some(Crossing {
                        shore: shore?,
                        water,
                        far: c,
                    });
                }
            },
            Some(crate::overland::Top::Water) => {
                if water.is_none() {
                    shore?;
                    water = Some((surface_water(w, x, z, feet.1)?, d));
                }
            }
            Some(crate::overland::Top::Lava) | None => return None,
        }
    }
    None
}

/// The next far point of an open-water trip from `from` on bearing `deg`: the first land seen
/// (true), else the last water surface seen before the view ends (false). Pure over the world.
pub fn open_far(w: &World, from: Cell, deg: f64, reach: i32) -> Option<(Cell, bool)> {
    let r = deg.to_radians();
    let (ux, uz) = (r.cos(), r.sin());
    let mut last = None;
    for d in 1..=reach {
        let x = from.0 + (ux * f64::from(d)).round() as i32;
        let z = from.2 + (uz * f64::from(d)).round() as i32;
        match crate::overland::top(w, x, z, from.1) {
            Some(crate::overland::Top::Land(c)) => return Some((c, true)),
            Some(crate::overland::Top::Water) => {
                if let Some(c) = surface_water(w, x, z, from.1) {
                    last = Some(c);
                }
            }
            Some(crate::overland::Top::Lava) | None => break,
        }
    }
    last.map(|c| (c, false))
}

/// An open-water start on bearing `deg`: land, then at least `min` columns of water with no
/// land after them as far as is seen. `far` is the last water surface seen. `None` when a far
/// shore is seen (the plain `crossing`'s case) or lava lies on the line.
pub fn open_crossing(w: &World, feet: Cell, deg: f64, reach: i32, min: i32) -> Option<Crossing> {
    let r = deg.to_radians();
    let (ux, uz) = (r.cos(), r.sin());
    let mut shore = None;
    let mut water = None;
    let mut far = None;
    let mut wet = 0;
    for d in 0..=reach {
        let x = feet.0 + (ux * f64::from(d)).round() as i32;
        let z = feet.2 + (uz * f64::from(d)).round() as i32;
        match crate::overland::top(w, x, z, feet.1) {
            Some(crate::overland::Top::Land(c)) => {
                if water.is_some() {
                    return None;
                }
                shore = Some(c);
            }
            Some(crate::overland::Top::Water) => {
                shore?;
                let s = surface_water(w, x, z, feet.1);
                if water.is_none() {
                    water = Some(s?);
                }
                if s.is_some() {
                    far = s;
                }
                wet += 1;
            }
            Some(crate::overland::Top::Lava) => return None,
            None => break,
        }
    }
    if wet < min {
        return None;
    }
    Some(Crossing {
        shore: shore?,
        water: water?,
        far: far?,
    })
}

/// Craft tasks an ocean's boat may take before the overland turns round it instead: planks from
/// a log or two, a table made or placed, the boat (five planks, 3x2: a table's grid).
pub const CRAFTS_MAX: u32 = 6;

/// Whether the held items lay recipe `r` in a 3x3 grid: each ingredient set has a held item with
/// as many as the cells that take it.
fn held_for(w: &World, r: &data::types::Recipe) -> bool {
    let mut need: Vec<(&'static [ItemKind], i32)> = Vec::new();
    for (_, set) in crate::craft::layout(r, 3) {
        match need.iter_mut().find(|(s, _)| *s == set) {
            Some(e) => e.1 += 1,
            None => need.push((set, 1)),
        }
    }
    need.iter()
        .all(|(set, n)| set.iter().any(|k| crate::craft::count(w, *k) >= *n))
}

/// The next craft toward a boat from what is held: a boat recipe the planks held lay (`true`:
/// at a table), else planks from a held log (`false`: the 2x2 grid); `None` with no wood.
pub fn boat_recipe(w: &World) -> Option<(&'static data::types::Recipe, bool)> {
    let boats = boat_items();
    if let Some(r) = data::generated::recipes::RECIPES
        .iter()
        .find(|r| boats.contains(&r.result) && held_for(w, r))
    {
        return Some((r, true));
    }
    let planks = data::generated::tags::item_tag("planks")?;
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| planks.contains(&r.result) && crate::barter::makeable(w, r))
        .map(|r| (r, false))
}
