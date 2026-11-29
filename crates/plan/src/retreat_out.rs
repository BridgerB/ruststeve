//! A retreat's way out of a pocket (issue 70, docs/problems/strafe.md wall L3): race 46157448809
//! rs-l00-b12 stood 3,600 ticks in its smelting pocket with a creeper 5 off up its one tunnel,
//! no route away (the stairs down began under stone at the head), and died when the creeper
//! came in. When the defend's flee finds no route at all (`Goal::AwayOpen`, then `Goal::Away`),
//! it tries, in order:
//!
//! - **Dig early**: the one seen block that opens a step away from the foe (the head cell of a
//!   step down or on the level, or the feet cell of one with its head open), when the dig ends
//!   before a creeper walking at `creeper_pace` could be inside `fuse_range`.
//! - **Wall off**: a carried full block into the cell of the foe's open way in, the farthest of
//!   it within reach of the bot.
//! - **Pillar**: one block up, placed under the feet at the top of a jump.
//!
//! Every try is bounded: `way_out_tries` a retreat, `way_out_ticks` each, and fails fast. Each
//! start and each result writes a "retreat way out: …" note; a try that cannot fire says why
//! once. Strict no X-ray: only seen cells (`cast::seen`); one never seen exposed is rock.

use std::collections::{BTreeMap, VecDeque};

use data::{BlockKind, ItemKind};
use physics::Controls;
use world::{Act, BlockPos, World};

use crate::dig::{Dig, DigStatus};
use crate::path::{Cell, feet_cell};

/// Blocks a wall or a pillar is made of, the commonest first: what a digging bot carries (the
/// seal's list, `escape::SEAL_BLOCKS`).
const WALL_BLOCKS: &[ItemKind] = &[
    ItemKind::Cobblestone,
    ItemKind::CobbledDeepslate,
    ItemKind::Dirt,
    ItemKind::Andesite,
    ItemKind::Granite,
    ItemKind::Diorite,
    ItemKind::Netherrack,
];

/// The player's block reach, eye to the cell's centre: the `block_interaction_range` attribute's
/// 4.5 (26.1.2's `Player.createAttributes`), less a half block for the click's point.
const REACH: f64 = 4.0;

/// A partial flee route that ends no farther from the foe than this past the bot is no room: the
/// way out starts instead (b12's partial route ended in its own pocket).
pub const ROOM_BLOCKS: f64 = 2.0;

/// How far round the feet the pocket's cells are read.
const POCKET_RADIUS: i32 = 3;

/// How far round the bot the foe's way in is searched, and the cells it may visit.
const WAY_IN_RADIUS: i32 = 8;
const WAY_IN_NODES: usize = 4000;

/// The deepest drop a dug step may lead to: `sprint::safe_drop`'s 3 (`LivingEntity.
/// calculateFallDamage`, `ceil(fallDistance - 3)`).
const SAFE_DROP: i32 = 3;

/// The numbers the way out runs on (config/goals.toml, `SurvivalRules`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    pub tries: u32,
    pub ticks: u64,
    pub pace: f64,
    pub fuse: f64,
}

impl Numbers {
    pub fn of(r: &crate::make::SurvivalRules) -> Self {
        Self {
            tries: r.way_out_tries,
            ticks: r.way_out_ticks,
            pace: r.creeper_pace,
            fuse: r.fuse_range,
        }
    }
}

/// A retreat's way out: the try running and the tries spent.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WayOut {
    pub tries: u32,
    pub run: Option<Try>,
    /// The last "none" said (its reason only, never the distance), so a try that cannot fire is
    /// noted once for each reason.
    #[serde(default)]
    pub said: Option<String>,
    /// The last dig refused (its cell and ticks), noted once.
    #[serde(default)]
    pub refused: Option<String>,
    /// A dig broke or a wall shut the foe's way in: the flee walks the way by route, not by away
    /// steps (70-planner's case v: away steps at 4.9 never took the stairs' drop), until the
    /// route ends or a try says none.
    #[serde(default)]
    pub opened: bool,
    /// "no way out" said this retreat.
    #[serde(default)]
    pub stated: bool,
    /// "the only route closes" said this retreat (CI 46210049272: it was said every tick).
    #[serde(default)]
    pub only_said: bool,
    /// The closing check stands down while the foe's way in is shut; noted when it begins.
    #[serde(default)]
    pub standing_down: bool,
    /// The cell the last wall was placed in.
    #[serde(default)]
    pub wall_at: Option<Cell>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Try {
    Dig {
        dig: Box<Dig>,
        cell: Cell,
        until: u64,
    },
    Wall {
        cell: Cell,
        item: ItemKind,
        until: u64,
        clicked: bool,
    },
    Pillar {
        feet: Cell,
        item: ItemKind,
        until: u64,
        clicked: bool,
    },
}

/// What a step of the way out did.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// A try ran this tick: send these.
    Running(Controls, Option<Act>),
    /// A try ended this tick (noted): the flee searches again.
    Ended,
    /// Nothing runs.
    Idle,
}

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

/// Seen and not full: a body may stand in it.
fn open(w: &World, c: Cell) -> bool {
    crate::cast::seen(w, c).is_some_and(|k| !full(Some(k)) && k != BlockKind::Lava)
}

fn centre((x, y, z): Cell) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn eye(body: &physics::Body) -> [f64; 3] {
    [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]]
}

fn wall_item(w: &World) -> Option<ItemKind> {
    let held = crate::held(w);
    WALL_BLOCKS
        .iter()
        .copied()
        .find(|k| held.get(k).copied().unwrap_or(0) > 0)
}

/// A floor within `SAFE_DROP` under a step's feet cell, every cell on the way open.
fn floor_under(w: &World, (x, y, z): Cell) -> bool {
    (1..=SAFE_DROP).any(|down| {
        full(crate::cast::seen(w, (x, y - down, z))) && (1..down).all(|up| open(w, (x, y - up, z)))
    })
}

/// The dig's ticks with the tool the dig will take (`dig::Dig`: the fastest held that gets the
/// drops), its finish margin and the hold's tick.
fn dig_ticks(w: &World, body: &physics::Body, k: BlockKind) -> Option<u64> {
    let items: Vec<ItemKind> = w
        .inventory
        .slots
        .values()
        .chain(w.inventory.carried.iter())
        .map(|(i, _)| *i)
        .collect();
    let tool = data::dig::best_tool(k, items).or_else(|| crate::dig::held_item(w));
    let t = crate::dig::break_ticks(k, tool, body.eye_in_water, body.on_ground)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let finish = (t as f64 * crate::dig::FINISH_MARGIN * crate::dig::slowdown(w)).ceil() as u64;
    Some(finish + crate::dig::FINISH_EXTRA_TICKS + 1)
}

/// Whether no tool held gets the block at `cell` faster than the hand: the dig is by hand.
fn by_hand(w: &World, cell: Cell) -> bool {
    let items: Vec<ItemKind> = w
        .inventory
        .slots
        .values()
        .chain(w.inventory.carried.iter())
        .map(|(i, _)| *i)
        .collect();
    kind(w, cell).is_none_or(|k| data::dig::best_tool(k, items).is_none())
}

/// The cells the body can stand in round the feet, walking on the level (two high, a floor),
/// within `POCKET_RADIUS`: rs-l00-b12's blocked step was from the pocket's other cell.
fn pocket(w: &World, f: Cell) -> Vec<Cell> {
    let stands =
        |c: Cell| open(w, c) && open(w, (c.0, c.1 + 1, c.2)) && full(kind(w, (c.0, c.1 - 1, c.2)));
    let mut seen = std::collections::BTreeSet::from([f]);
    let mut queue = VecDeque::from([f]);
    let mut out = Vec::new();
    while let Some(c) = queue.pop_front() {
        out.push(c);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (c.0 + dx, c.1, c.2 + dz);
            if (n.0 - f.0).abs() <= POCKET_RADIUS
                && (n.2 - f.2).abs() <= POCKET_RADIUS
                && !seen.contains(&n)
                && stands(n)
            {
                seen.insert(n);
                queue.push_back(n);
            }
        }
    }
    out
}

/// The one block whose dig opens a step out of the pocket farther from the foe than the bot is:
/// the step's head cell over an open feet cell with a floor within `SAFE_DROP`, or its feet cell
/// under an open head; within reach, the cheapest, then the most gained. With the dig's ticks.
fn dig_cell(w: &World, body: &physics::Body, foe: [f64; 3]) -> Option<(Cell, u64)> {
    let now = flat(body.pos, foe);
    let e = eye(body);
    let mut best: Option<(u64, i64, Cell)> = None;
    for s in pocket(w, feet_cell(body.pos)) {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let feet = (s.0 + dx, s.1, s.2 + dz);
            let head = (feet.0, feet.1 + 1, feet.2);
            let gain = flat(centre(feet), foe) - now;
            if gain < 0.5 {
                continue;
            }
            let target = match (open(w, feet), open(w, head)) {
                (true, false) if floor_under(w, feet) => head,
                (false, true) if full(kind(w, (feet.0, feet.1 - 1, feet.2))) => feet,
                _ => continue,
            };
            if distance(e, centre(target)) > REACH {
                continue;
            }
            let Some(k) = crate::cast::seen(w, target).filter(|k| full(Some(*k))) else {
                continue;
            };
            let Some(t) = dig_ticks(w, body, k) else {
                continue;
            };
            #[allow(clippy::cast_possible_truncation)]
            let key = (t, -((gain * 100.0) as i64), target);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
    }
    best.map(|(t, _, c)| (c, t))
}

/// The foe's open way in to the bot (feet cells whose head is open too, six-connected, seen),
/// listed from the bot's feet out to the foe's cell; empty when there is none.
/// Whether the foe at `foe` has no open way in to the body at `body` (`way_in` empty, seen cells
/// only): its distance through stone is no step toward it.
pub fn shut(w: &World, foe: [f64; 3], body: [f64; 3]) -> bool {
    way_in(w, feet_cell(foe), feet_cell(body)).is_empty()
}

/// "the only route closes" said once a retreat.
pub fn say_only_route(way: &mut WayOut, notes: &mut Vec<String>, note: String) {
    if !way.only_said {
        notes.push(note);
        way.only_said = true;
    }
}

fn way_in(w: &World, from: Cell, to: Cell) -> Vec<Cell> {
    let passable = |c: Cell| open(w, c) && open(w, (c.0, c.1 + 1, c.2));
    let near = |c: Cell| {
        (c.0 - to.0).abs() <= WAY_IN_RADIUS
            && (c.1 - to.1).abs() <= WAY_IN_RADIUS
            && (c.2 - to.2).abs() <= WAY_IN_RADIUS
    };
    let mut back: BTreeMap<Cell, Cell> = BTreeMap::new();
    let mut queue = VecDeque::from([from]);
    back.insert(from, from);
    while let Some(c) = queue.pop_front() {
        if c == to {
            let mut path = vec![c];
            let mut at = c;
            while let Some(&p) = back.get(&at) {
                if p == at {
                    break;
                }
                path.push(p);
                at = p;
            }
            return path;
        }
        if back.len() > WAY_IN_NODES {
            break;
        }
        for n in memory::neighbours(c) {
            if near(n) && !back.contains_key(&n) && (n == to || passable(n)) {
                back.insert(n, c);
                queue.push_back(n);
            }
        }
    }
    Vec::new()
}

/// The wall's cell: on the foe's way in, the farthest from the bot still in reach, clear of both
/// bodies, with a full block beside it to click.
fn wall_cell(w: &World, body: &physics::Body, foe: [f64; 3]) -> Result<(Cell, Cell, i8), String> {
    let f = feet_cell(body.pos);
    let path = way_in(w, feet_cell(foe), f);
    if path.is_empty() {
        return Err("no open way in from the foe".to_owned());
    }
    let e = eye(body);
    // The path runs from the feet out to the foe: from its far end, the first cell in reach.
    path.iter()
        .rev()
        .copied()
        .filter(|c| *c != f && *c != (f.0, f.1 + 1, f.2))
        .filter(|c| distance(e, centre(*c)) <= REACH)
        .filter(|c| distance(centre(*c), [foe[0], foe[1] + 0.5, foe[2]]) > 1.0)
        .filter(|c| distance(centre(*c), [body.pos[0], body.pos[1] + 0.5, body.pos[2]]) > 0.9)
        .find_map(|c| {
            crate::escape::against(c, |n| full(crate::cast::seen(w, n)))
                .map(|(on, face)| (c, on, face))
        })
        .ok_or_else(|| "no cell of the way in to wall within reach".to_owned())
}

impl WayOut {
    fn none(&mut self, notes: &mut Vec<String>, why: &str, label: &str) {
        self.opened = false;
        if self.said.as_deref() != Some(why) {
            notes.push(format!("retreat way out: none ({why}), {label}"));
            self.said = Some(why.to_owned());
        }
    }

    /// The flee found no route: start the first try that can run. `label` is "<kind> <id> at
    /// <d>" for the notes. Whether one started.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        w: &World,
        body: &physics::Body,
        foe: [f64; 3],
        n: Numbers,
        tick: u64,
        notes: &mut Vec<String>,
        label: &str,
    ) -> bool {
        if self.run.is_some() {
            return true;
        }
        if self.tries >= n.tries {
            self.none(notes, &format!("{} tries spent", self.tries), label);
            return false;
        }
        let d = distance(body.pos, foe);
        // Dig early: never inside the fuse range, never a dig the foe could close in on while
        // its way in is open. A wall placed shuts it: the dig goes next, not a stand (b12).
        let mut why: Vec<String> = Vec::new();
        let shut = way_in(w, feet_cell(foe), feet_cell(body.pos)).is_empty();
        match dig_cell(w, body, foe) {
            Some((cell, t)) => {
                #[allow(clippy::cast_precision_loss)]
                let closes = t as f64 * n.pace;
                if d <= n.fuse || (!shut && d - n.fuse <= closes) || t > n.ticks {
                    let key = format!("{cell:?} {t}");
                    if self.refused.as_deref() != Some(key.as_str()) {
                        notes.push(format!(
                            "retreat way out: dig {cell:?} refused, {label}, dig {t} ticks"
                        ));
                        self.refused = Some(key);
                    }
                    why.push("dig refused".to_owned());
                } else {
                    let mut dig = Dig::new(w, cell, tick);
                    dig.drop = None;
                    self.tries += 1;
                    self.said = None;
                    let way = if shut { ", its way in shut" } else { "" };
                    // No tool for it: a soft block (dirt, sand, gravel, leaves) is still dug,
                    // by hand, when `dig::break_ticks` with none beats the foe's coming.
                    let how = if by_hand(w, cell) { " by hand" } else { "" };
                    notes.push(format!(
                        "retreat way out: dig {cell:?}{how}, {label}, dig {t} ticks{way}"
                    ));
                    self.run = Some(Try::Dig {
                        dig: Box::new(dig),
                        cell,
                        until: tick + n.ticks,
                    });
                    return true;
                }
            }
            None => why.push("no block to dig away".to_owned()),
        }
        let Some(item) = wall_item(w) else {
            why.push("no full block carried".to_owned());
            self.none(notes, &why.join("; "), label);
            self.no_way_out(notes, &why.join("; "), shut);
            return false;
        };
        match wall_cell(w, body, foe) {
            Ok((cell, on, face)) => {
                self.tries += 1;
                self.said = None;
                notes.push(format!(
                    "retreat way out: wall {cell:?} on {on:?} face {face} with {item:?}, {label}"
                ));
                self.run = Some(Try::Wall {
                    cell,
                    item,
                    until: tick + n.ticks,
                    clicked: false,
                });
                return true;
            }
            Err(e) => why.push(e),
        }
        let f = feet_cell(body.pos);
        let room = open(w, (f.0, f.1 + 2, f.2)) && open(w, (f.0, f.1 + 1, f.2));
        let floor = full(kind(w, (f.0, f.1 - 1, f.2)));
        if room && floor && body.on_ground {
            self.tries += 1;
            self.said = None;
            notes.push(format!(
                "retreat way out: pillar at {f:?} with {item:?}, {label}"
            ));
            self.run = Some(Try::Pillar {
                feet: f,
                item,
                until: tick + n.ticks,
                clicked: false,
            });
            return true;
        }
        why.push(
            if room {
                "no floor to pillar on"
            } else {
                "no head room to pillar"
            }
            .to_owned(),
        );
        self.none(notes, &why.join("; "), label);
        self.no_way_out(notes, &why.join("; "), shut);
        false
    }

    /// No dig, no wall, no pillar, no route and no step away, the foe's way in open: said once a
    /// retreat, as a wall to read (docs/problems/strafe.md), never as a plan.
    fn no_way_out(&mut self, notes: &mut Vec<String>, why: &str, shut: bool) {
        if !shut && !self.stated {
            notes.push(format!("retreat way out: no way out: {why}"));
            self.stated = true;
        }
    }

    /// `start`, and the try's first tick when one started: whether one did, and what to send.
    #[allow(clippy::too_many_arguments)]
    pub fn now(
        &mut self,
        w: &World,
        body: &physics::Body,
        foe: [f64; 3],
        n: Numbers,
        tick: u64,
        notes: &mut Vec<String>,
        label: &str,
    ) -> (bool, Option<(Controls, Option<Act>)>) {
        if !self.start(w, body, foe, n, tick, notes, label) {
            return (false, None);
        }
        match self.step(w, body, foe, n, tick, notes, label) {
            Outcome::Running(c, act) => (true, Some((c, act))),
            Outcome::Ended | Outcome::Idle => (true, None),
        }
    }

    /// One tick of the try running.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        w: &World,
        body: &physics::Body,
        foe: [f64; 3],
        n: Numbers,
        tick: u64,
        notes: &mut Vec<String>,
        label: &str,
    ) -> Outcome {
        let Some(run) = &mut self.run else {
            return Outcome::Idle;
        };
        let d = distance(body.pos, foe);
        let still = Controls::default();
        let (what, cell, until) = match run {
            Try::Dig { cell, until, .. } => ("dig", *cell, *until),
            Try::Wall { cell, until, .. } => ("wall", *cell, *until),
            Try::Pillar { feet, until, .. } => ("pillar", *feet, *until),
        };
        let end = |me: &mut Self, notes: &mut Vec<String>, result: &str| {
            notes.push(format!(
                "retreat way out: {what} {cell:?} {result}, {label}"
            ));
            me.run = None;
            Outcome::Ended
        };
        if tick >= until {
            return end(self, notes, &format!("budget spent ({} ticks)", n.ticks));
        }
        match run {
            Try::Dig { dig, cell, .. } => {
                // Never stand digging inside the fuse range: the away steps or the wall go first.
                if d <= n.fuse {
                    return end(self, notes, "given up, inside the fuse range");
                }
                let (mut c, act, status) = dig.step(w, tick);
                let (yaw, pitch) = crate::walk::look_at(eye(body), centre(*cell));
                c.yaw = yaw;
                c.pitch = Some(pitch);
                match status {
                    DigStatus::Running => Outcome::Running(c, act),
                    DigStatus::Done => {
                        self.opened = true;
                        end(self, notes, "broken")
                    }
                    DigStatus::Failed(f) => end(self, notes, &format!("refused ({f:?})")),
                }
            }
            Try::Wall {
                cell,
                item,
                clicked,
                ..
            } => {
                if full(kind(w, *cell)) {
                    let at = *cell;
                    self.opened = true;
                    self.wall_at = Some(at);
                    return end(self, notes, "placed");
                }
                if *clicked {
                    return Outcome::Running(still, None);
                }
                let Some((on, face)) = crate::escape::against(*cell, |c| full(kind(w, c))) else {
                    return end(self, notes, "refused (nothing to place against)");
                };
                let (yaw, pitch) = crate::walk::look_at(eye(body), centre(on));
                let look = Controls {
                    yaw,
                    pitch: Some(pitch),
                    ..still
                };
                match crate::hold::toward(w, *item) {
                    crate::hold::Hold::Held => {
                        *clicked = true;
                        Outcome::Running(
                            look,
                            Some(Act::UseOn {
                                pos: BlockPos::new(on.0, on.1, on.2),
                                face,
                            }),
                        )
                    }
                    crate::hold::Hold::Act(a) => Outcome::Running(look, Some(a)),
                    crate::hold::Hold::Wait => Outcome::Running(look, None),
                    crate::hold::Hold::Missing => end(self, notes, "refused (the block is gone)"),
                }
            }
            Try::Pillar {
                feet,
                item,
                clicked,
                ..
            } => {
                if full(kind(w, *feet)) {
                    return end(self, notes, "placed");
                }
                let under = (feet.0, feet.1 - 1, feet.2);
                let look = Controls {
                    pitch: Some(90.0),
                    yaw: crate::walk::yaw_to(body.pos, foe),
                    ..still
                };
                if *clicked {
                    return Outcome::Running(look, None);
                }
                match crate::hold::toward(w, *item) {
                    crate::hold::Hold::Held => {}
                    crate::hold::Hold::Act(a) => return Outcome::Running(look, Some(a)),
                    crate::hold::Hold::Wait => return Outcome::Running(look, None),
                    crate::hold::Hold::Missing => {
                        return end(self, notes, "refused (the block is gone)");
                    }
                }
                // Up first; the block goes under the feet once they are clear of its cell.
                if body.pos[1] < f64::from(feet.1) + 1.0 {
                    return Outcome::Running(
                        Controls {
                            jump: body.on_ground,
                            ..look
                        },
                        None,
                    );
                }
                *clicked = true;
                Outcome::Running(
                    look,
                    Some(Act::UseOn {
                        pos: BlockPos::new(under.0, under.1, under.2),
                        face: 1,
                    }),
                )
            }
        }
    }
}
