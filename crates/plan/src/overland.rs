//! Overland to the fix (issue 19e, docs/problems/eyes-stronghold.md): the far walk on the
//! overworld's surface from where the bot came up to the eyes' fix, 1,280 to 2,816 blocks from
//! the origin for the first ring, by day, with a hut at night.
//!
//! - **Legs** of `leg_min` to `leg_max` blocks on the bearing to the fix, each to a cell on seen
//!   ground (the top block of a loaded column, a full block with two open cells over it: issue
//!   17's lesson, a leg aimed at rock is no leg), searched as a far walk that may bridge over
//!   water with held blocks (a river; `path::Cells::far_over_water`), `bridge_max` at most.
//! - **Water**: a run of water `ocean_wide` or wider on the bearing is an ocean: gone round, the
//!   bearing turned toward the side with more land seen (the fix's side on a tie). Known geography
//!   may add travel points round one (`around`, Bridger's ruling; empty until the map shows one).
//! - **Progress invariants**: a leg that comes no nearer its target in `leg_stall_ticks` turns the
//!   bearing `turn_deg` and notes it; the distance to the fix falls `progress_blocks` per
//!   `progress_ticks` of walking, else a note and a turn. Health under the danger line, with a
//!   way to heal, means a hut and a meal, never onward.
//! - **Night**: from `DUSK_MARGIN` before dusk a hut (`cover::hut_block`) round the body and a wait
//!   for the day; raw meat held is cooked in it when a furnace stands or is held; then the hut is
//!   opened on the bearing's side.
//! - **Done** once a frame is seen (the stronghold task's), or within `arrive` of the fix (the
//!   stronghold's search starts there).
//!
//! A ledger note per leg: "overland leg N: X blocks to the fix (err E), health H, food F, eyes K".

use data::{BlockKind, ItemKind};
use world::{BlockPos, World};

use crate::path::{self, Cell, Class, Goal};
use crate::walk::Walk;
use crate::{Plan, Task};

/// Whether a night's hut is passed over: the fix is within `push` blocks (over 0) and the bot
/// is not hurt. The search at the fix is underground, where the night is no danger. Race
/// 50652761986 lane 1 (jungle) stood 150 blocks from its fix at dusk (31,380), waited 11,900
/// ticks in a hut, arrived at 44,820 and was two levels into the search at the cap.
#[must_use]
pub fn night_push(off: f64, push: f64, hurt: bool) -> bool {
    push > 0.0 && off <= push && !hurt
}

/// `[overland]` in `config/goals.toml`: every number has its source there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OverlandRules {
    pub leg_min: i32,
    pub leg_max: i32,
    pub leg_reach: f64,
    pub leg_stall_ticks: u64,
    pub leg_tries: u32,
    pub turn_deg: f64,
    pub progress_blocks: f64,
    pub progress_ticks: u64,
    pub ocean_wide: i32,
    pub bridge_keep: i64,
    pub bridge_max: usize,
    pub bridge_fits: bool,
    /// A far walk whose search ran out of ground within this many expansions is refused
    /// (`pocket`); 0: off.
    pub pocket_expansions: u64,
    pub arrive: f64,
    pub hut_max: u32,
    pub heal_to: f32,
    pub heal_ticks: u64,
    pub scan_step: i32,
    /// The way holds the nearest it came to the fix: this many blocks over it and the turn is
    /// dropped, and a leg turned past 90 degrees is `leg_min` long at most. 0: off.
    pub hold_near: f64,
    /// The filler restock: under `filler_min` bridge blocks held before a new leg, dirt is dug
    /// from the ground beside the feet up to `filler_to`. `filler_min` 0: off.
    pub filler_min: i64,
    pub filler_to: i64,
    /// The hold is at most this share of the nearest the way came to the fix (`hold_for`), so
    /// it tightens as the fix nears. 0: off, `hold_near` at any distance.
    pub hold_share: f64,
    /// Travel points (x, z) round a known ocean, in order (Bridger's geography ruling; each
    /// with its source in the config). Empty: none.
    pub around: Vec<[i32; 2]>,
    /// Development only (a dev start's race before the eyes' fix exists): a fix (x, z) used
    /// while none is held, noted as such. Never set on a merged branch.
    pub dev_fix: Option<[f64; 2]>,
    /// A leg's walk reads seagrass and kelp as water (`path::Cells::wet_plants`). Off: as before.
    pub wet_plants: bool,
    /// No night hut is begun with the fix within this many blocks: the legs go on to it
    /// (`night_push`). A hurt bot still huts. 0: off, a hut every night as before.
    pub night_push: f64,
    /// A leg's bridge is laid in air only with ground or a fluid within this many cells under
    /// the laid block (`path::Cells::air_drop`). 0: off, at any height.
    pub bridge_air_drop: i32,
    /// A leg with no walk while the feet or the head are in water turns no bearing: the leg
    /// is held for the water escape (`turn_held`). Off: every refused leg turns.
    pub afloat_no_turn: bool,
}

impl Default for OverlandRules {
    fn default() -> Self {
        Self {
            leg_min: 64,
            leg_max: 128,
            leg_reach: 6.0,
            leg_stall_ticks: 600,
            leg_tries: 3,
            turn_deg: 30.0,
            hold_near: 0.0,
            filler_min: 0,
            filler_to: 96,
            hold_share: 0.0,
            progress_blocks: 32.0,
            progress_ticks: 1200,
            ocean_wide: 64,
            bridge_keep: 32,
            bridge_max: 40,
            bridge_fits: false,
            pocket_expansions: 0,
            arrive: 24.0,
            hut_max: 24,
            heal_to: 16.0,
            heal_ticks: 2400,
            scan_step: 8,
            around: Vec::new(),
            dev_fix: None,
            wet_plants: false,
            night_push: 0.0,
            bridge_air_drop: 0,
            afloat_no_turn: false,
        }
    }
}

/// One leg in hand.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OverLeg {
    pub n: u32,
    pub from: Cell,
    pub target: Cell,
    pub began: u64,
    /// The nearest the feet came to the target on the plane, and when.
    pub best: f64,
    pub best_at: u64,
    pub tries: u32,
}

/// Why a hut is up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HutWhy {
    #[default]
    Night,
    Hurt,
}

/// A hut in hand: why, when begun, blocks placed, closed, and the cook's and the exit's state.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Hut {
    pub why: HutWhy,
    pub began: u64,
    pub blocks: u32,
    pub at: u64,
    pub closed: bool,
    pub cooked: bool,
    pub furnace_placed: bool,
    pub health0: f32,
    /// The wall cells dug to leave, once the wait is over.
    pub leaving: bool,
    pub out_digs: u32,
}

/// What the overland holds between looks. Every field defaults.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OverlandState {
    /// The last tick a night's hut was passed over for a fix near by (`night_push`), and how
    /// many times in the run.
    pub pushed_at: u64,
    pub pushes: u32,
    /// The fix walked to: its point on the plane and its error (the larger of along and across);
    /// set from `Plan.fix` (the eyes', Q3) by the caller.
    pub fix: Option<([f64; 2], f64)>,
    /// `fix` is a walk point for the next throw (`Plan::eyes_way`), not the eyes' fix: its
    /// arrival starts no search.
    pub way: bool,
    /// A throw's spot moved off its point (`nudges` times) after the throw waited there from
    /// `wait_from`: the point it came from, for the next `eyes_way` to be measured against.
    pub way_base: Option<[f64; 2]>,
    pub nudges: u32,
    pub wait_from: Option<u64>,
    /// Leg walks refused in a row (`TUNNEL_AFTER` of them: the leg by tunnel).
    pub walk_fails: u32,
    pub legs: u32,
    pub leg: Option<OverLeg>,
    /// The bearing's turn off the line to the fix, degrees (left positive), from stalls and
    /// oceans; eased back by `turn_deg` after each leg done.
    pub turn: f64,
    /// The side the last turn took: 1 left, -1 right.
    pub side: i8,
    /// The progress mark: the distance to the fix, and the walking tick it was set.
    pub mark: Option<(f64, u64)>,
    pub hut: Option<Hut>,
    pub huts: u32,
    /// Travel points (`around`) reached.
    pub around_done: usize,
    pub arrived: bool,
    pub over_noted: bool,
    pub turns: u32,
    pub stalls: u32,
    pub oceans: u32,
    /// Boat crossings refused for water under `[boats] cross_min` wide.
    pub narrow: u32,
    /// Craft tasks begun toward a boat for an ocean ahead (issue 73b), up to
    /// `boat_trip::CRAFTS_MAX`.
    pub boat_crafts: u32,
    /// Boat trips begun over open water (`[boats] open_water`), up to
    /// `boat_trip::OPEN_TRIPS_MAX`.
    pub open_trips: u32,
    /// The nearest the way came to its fix, and whether the turn was dropped for the distance
    /// held now (`hold_near`; once an excursion).
    pub nearest: Option<f64>,
    pub held: bool,
    /// The filler restock in hand (its first tick, digs made, filler held at its start), and
    /// restocks begun in the run (`RESTOCKS_MAX` at most).
    pub restock: Option<(u64, u32, i64)>,
    pub restocks: u32,
    /// Where the restock in hand began (its cells are those round this one), and its first pit
    /// with whether the walk into it was begun.
    pub restock_base: Option<Cell>,
    pub restock_pit: Option<(Cell, bool)>,
    /// Looks a leg with no walk was held afloat instead of turned (`afloat_no_turn`), and the
    /// tick of the last note of it.
    pub afloat_holds: u32,
    pub afloat_noted: u64,
}

/// The hold at `nearest` from the fix: `hold`, or with a `share` over 0 at most that share of
/// `nearest`, never under `leg_min` (a turned leg's sidestep). Race 50656613726 lane 0
/// (mountain-portal) came to 183 off its fix, was turned 90 to 150 degrees by the progress rule
/// and went out to 457 off before a hold of 256 dropped the turn: 25,000 ticks from 185 off to
/// its arrival.
#[must_use]
pub fn hold_for(hold: f64, share: f64, nearest: f64, leg_min: i32) -> f64 {
    if hold <= 0.0 || share <= 0.0 {
        return hold;
    }
    hold.min((nearest * share).max(f64::from(leg_min)))
}

/// What `hold_near` asks at `d` from the fix with the nearest `nearest`: the turn dropped when
/// the way is `hold` or more over the nearest and was not yet (`held`); `held` is given up
/// again once the way is back within half of it. Returns (drop the turn, the new `held`).
#[must_use]
pub fn hold_step(d: f64, nearest: f64, hold: f64, held: bool) -> (bool, bool) {
    if hold <= 0.0 {
        return (false, false);
    }
    let over = d - nearest;
    if over >= hold && !held {
        (true, true)
    } else if over <= hold / 2.0 {
        (false, false)
    } else {
        (false, held)
    }
}

/// A leg's length under `hold_near`: a leg turned past 90 degrees walks away from the fix, so
/// it is a sidestep of `leg_min` at most; else `len`.
#[must_use]
pub fn held_len(len: i32, turn: f64, leg_min: i32, hold: f64) -> i32 {
    if hold > 0.0 && turn.abs() > 90.0 {
        len.min(leg_min)
    } else {
        len
    }
}

/// The progress mark while walking: none while a filler restock is in hand, so it starts again
/// at the restock's end as it does at a hut's. A restock's digs are not walking: race
/// 50671188841 lane 1 (mountain-portal) dug 41 blocks in 3,915 ticks and 48 in 15,811 where it
/// stood, and the progress rule turned the way three times in each ("the fix came 3 nearer in
/// 1200 walking ticks"); 13 turns in all, 245 to 305 off its fix from 50,040 to the cap.
#[must_use]
pub fn mark_walking(mark: Option<(f64, u64)>, restocking: bool) -> Option<(f64, u64)> {
    if restocking { None } else { mark }
}

/// Digs of one filler restock at most, and restocks a run.
pub const RESTOCK_DIGS: u32 = 96;
pub const RESTOCKS_MAX: u32 = 12;
/// How far on the plane a restock's dig may be from the feet (a hand's reach is 4.5).
pub const RESTOCK_REACH: i32 = 4;

/// Whether a ground cell may be dug for filler: grass or dirt (dug by hand, a dirt each) with
/// nothing solid or wet over it, a solid block under it (no hole opened into a cave) and no
/// water or lava beside it (`wet`).
#[must_use]
pub fn restock_ok(cell: Option<BlockKind>, over: Class, under: Class, wet: bool) -> bool {
    matches!(cell, Some(BlockKind::GrassBlock | BlockKind::Dirt))
        && over == Class::Clear
        && under == Class::Solid
        && !wet
}

/// The restock's next cell from `cells` (`restock_ground` round where it began): the nearest
/// to the feet on the plane. From inside the first pit these are walls on the feet's level, so
/// each drop lies where the feet can take it (race 50594419531 lane 1: three of six digs from
/// above ended "Uncollected", the dirt in a pit one under the feet, 320 ticks each).
/// Only a cell within `RESTOCK_REACH` of the feet on the plane and 2 in height: race
/// 50630269640 lane 0 was driven 54 blocks off its pit by a creeper and asked for the dig at
/// (-198, 93, -1657) from (-224, 74, -1610) 38 times, each refused after 300 ticks, to its end.
/// None in reach ends the restock.
#[must_use]
pub fn restock_next(cells: &[Cell], feet: Cell) -> Option<Cell> {
    cells
        .iter()
        .copied()
        .filter(|c| {
            (c.0 - feet.0).pow(2) + (c.2 - feet.2).pow(2) <= RESTOCK_REACH.pow(2)
                && (c.1 - feet.1).abs() <= 2
        })
        .min_by_key(|c| ((c.0 - feet.0).pow(2) + (c.2 - feet.2).pow(2), *c))
}

/// Ground cells to dig for filler: on the floor's level (one under the feet), 1 to 3 out on the
/// plane (never the block the feet stand on), `restock_ok`, nearest first.
pub fn restock_ground(w: &World, feet: Cell) -> Vec<Cell> {
    let class = |c: Cell| path::classify(w.state_at(BlockPos::new(c.0, c.1, c.2)));
    let kind = |c: Cell| w.block_at(BlockPos::new(c.0, c.1, c.2));
    let mut out: Vec<(i32, Cell)> = Vec::new();
    for dx in -3i32..=3 {
        for dz in -3i32..=3 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let c = (feet.0 + dx, feet.1 - 1, feet.2 + dz);
            let wet = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(x, z)| matches!(class((c.0 + x, c.1, c.2 + z)), Class::Water | Class::Lava));
            if restock_ok(
                kind(c),
                class((c.0, c.1 + 1, c.2)),
                class((c.0, c.1 - 1, c.2)),
                wet,
            ) {
                out.push((dx * dx + dz * dz, c));
            }
        }
    }
    out.sort_unstable();
    out.into_iter().map(|(_, c)| c).collect()
}

/// Ticks between the notes of a leg held afloat.
pub const AFLOAT_NOTE_TICKS: u64 = 200;

/// Is a leg with no walk held instead of turned: asked for (`on`) and the bot is in water. A
/// walk refused there is refused for where the bot floats, on every bearing alike: race
/// 50656613726 lane 2 (mountain-portal) had 118 legs refused in 500 ticks at (-6, 62, -724),
/// each one a turn, left the water 150 degrees off its line and walked from 224 to 488 off;
/// race 50660661931 lane 2 (jungle) had 127 at (-159, 62, -232) and ended 1,392 off.
#[must_use]
pub fn turn_held(on: bool, afloat: bool) -> bool {
    on && afloat
}

impl OverlandState {
    /// A new target: the eyes' fix (`way` false) or a throw's walk point (`way` true). The leg,
    /// the progress mark and the arrival go with the old one; the turn and the counts stay.
    pub fn retarget(&mut self, fix: ([f64; 2], f64), way: bool) {
        self.fix = Some(fix);
        self.way = way;
        self.leg = None;
        self.mark = None;
        self.nearest = None;
        self.held = false;
        self.arrived = false;
        self.wait_from = None;
    }
}

/// Whether a route's bridge can be laid to its end with `keep` blocks still held: the search
/// bridges only while `keep` are held, so a longer bridge stops in the middle (race 50531312433:
/// 50 held, 39 to bridge, keep 32; bridging went off at 31 held with the bot 7 over the sea on its
/// 19th block, and every walk from there had no route to the cap).
#[must_use]
pub fn bridge_fits(held: i64, keep: i64, bridges: usize) -> bool {
    held - i64::try_from(bridges).unwrap_or(i64::MAX) >= keep
}

/// What a column's top shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// A standing cell on its top block.
    Land(Cell),
    Water,
    Lava,
}

/// The top of a loaded column within 48 of the feet's height: the first block from the top that
/// is not open air, a plant or a tree's (leaves and logs are looked through). A face to the sky is
/// an exposed face: no X-ray. `None` when the column is not loaded or nothing is found.
pub fn top(w: &World, x: i32, z: i32, near_y: i32) -> Option<Top> {
    if !w.columns.contains_key(&BlockPos::new(x, near_y, z).chunk()) {
        return None;
    }
    let tree = |k: BlockKind| {
        ["leaves", "logs"]
            .iter()
            .filter_map(|t| data::generated::tags::block_tag(t))
            .any(|ks| ks.contains(&k))
    };
    let mut cells = path::Cells::new(w);
    for y in (near_y - 48..=near_y + 48).rev() {
        let Some(k) = w.block_at(BlockPos::new(x, y, z)) else {
            continue;
        };
        if matches!(k, BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir) || tree(k) {
            continue;
        }
        match cells.at((x, y, z)) {
            Class::Water => return Some(Top::Water),
            Class::Lava => return Some(Top::Lava),
            Class::Clear => {}
            Class::Solid => {
                let c = (x, y + 1, z);
                return cells.standable(c).then_some(Top::Land(c));
            }
            Class::Awkward | Class::Unknown => return None,
        }
    }
    None
}

/// The unit vector on the plane at `deg` degrees from +x toward +z.
fn unit(deg: f64) -> (f64, f64) {
    let r = deg.to_radians();
    (r.cos(), r.sin())
}

/// The bearing in degrees from `from` to `to` on the plane (+x 0, +z 90).
pub fn bearing(from: [f64; 2], to: [f64; 2]) -> f64 {
    (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees()
}

/// The run of water on a bearing from `feet`: blocks from the first water-topped column to the
/// next land (or the last loaded column), in `step`s, up to `reach`; 0 with no water. Pure over
/// the world.
pub fn water_run(w: &World, feet: Cell, deg: f64, reach: i32, step: i32) -> i32 {
    let (ux, uz) = unit(deg);
    let mut start: Option<i32> = None;
    let mut last = 0;
    let mut d = step;
    while d <= reach {
        let x = feet.0 + (ux * f64::from(d)).round() as i32;
        let z = feet.2 + (uz * f64::from(d)).round() as i32;
        match top(w, x, z, feet.1) {
            Some(Top::Water) => {
                start.get_or_insert(d);
                last = d;
            }
            Some(Top::Land(_)) if start.is_some() => break,
            None if start.is_some() => break,
            Some(Top::Land(_) | Top::Lava) | None => {}
        }
        d += step;
    }
    start.map_or(0, |s| last - s + step)
}

/// Land columns seen on a bearing from `feet` out to `reach`.
fn land_on(w: &World, feet: Cell, deg: f64, reach: i32, step: i32) -> usize {
    let (ux, uz) = unit(deg);
    (1..=reach / step.max(1))
        .filter(|k| {
            let d = f64::from(k * step);
            let x = feet.0 + (ux * d).round() as i32;
            let z = feet.2 + (uz * d).round() as i32;
            matches!(top(w, x, z, feet.1), Some(Top::Land(_)))
        })
        .count()
}

/// A leg's target on a bearing: a standing cell on seen ground, the farthest of `len` down to
/// half `leg_min` in `step`s, straight on first, then `step` and twice it aside. Pure over the
/// world.
pub fn leg_target(w: &World, feet: Cell, deg: f64, len: i32, min: i32, step: i32) -> Option<Cell> {
    let (ux, uz) = unit(deg);
    let (px, pz) = (-uz, ux);
    let mut d = len;
    while d >= (min / 2).max(step) {
        for aside in [0, step, -step, 2 * step, -2 * step] {
            let x = feet.0 + (ux * f64::from(d) + px * f64::from(aside)).round() as i32;
            let z = feet.2 + (uz * f64::from(d) + pz * f64::from(aside)).round() as i32;
            if let Some(Top::Land(c)) = top(w, x, z, feet.1) {
                return Some(c);
            }
        }
        d -= step;
    }
    None
}

fn flat_d(a: Cell, b: Cell) -> f64 {
    f64::from(a.0 - b.0).hypot(f64::from(a.2 - b.2))
}

fn centre_of(c: Cell) -> [f64; 2] {
    [f64::from(c.0) + 0.5, f64::from(c.2) + 0.5]
}

/// Raw meat a furnace cooks into safe food (the cook's kinds).
const RAW: [ItemKind; 4] = [
    ItemKind::Beef,
    ItemKind::Porkchop,
    ItemKind::Mutton,
    ItemKind::Chicken,
];

impl Plan {
    pub(crate) fn overland_rules(&self) -> OverlandRules {
        self.table
            .as_ref()
            .map(|t| t.overland.clone())
            .unwrap_or_default()
    }

    fn overland_state(&self, w: &World, d: f64, err: f64) -> String {
        format!(
            "{d:.0} blocks to the fix (err {err:.0}), health {:?}, food {:?}, eyes {}",
            w.player.health,
            w.player.food,
            crate::craft::count(w, ItemKind::EnderEye)
        )
    }

    // >>> overland (Q4, issue 19e): the planner's one entry to the overland.
    /// The next step toward the fix (`OverlandState::fix`, set from the eyes' `Plan.fix`): a
    /// leg's far walk, a hut block, a wait, a meal's cook, a dig out of the hut, or `Task::Idle`
    /// to look again. `None` once a frame is seen (the stronghold task takes over), on arrival
    /// within `arrive` of the fix (the stronghold's search starts; `StrongholdState::at_fix` is
    /// set), with no fix, or outside the overworld.
    pub fn overland_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if w.dimension
            .as_ref()
            .is_none_or(|d| d.name != crate::stronghold::OVERWORLD)
        {
            return None;
        }
        let rules = self.overland_rules();
        if self.overland.fix.is_none()
            && let Some(p) = rules.dev_fix
        {
            self.overland.fix = Some((p, 0.0));
            self.note(
                tick,
                format!("overland dev fix {p:?}"),
                "development only: [overland] dev_fix, never a real race's".to_owned(),
            );
        }
        let (fix, err) = self.overland.fix?;
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let here = centre_of(feet);
        let d = (fix[0] - here[0]).hypot(fix[1] - here[1]);
        // Frames seen: the stronghold task's.
        let frames = crate::stronghold::frames_near(w, self.stronghold_frame_chunks());
        // >>> E2 (issue 20c): the End kit's legs for wood run with the frames on record.
        let wood_legs = self.end_portal.wood_legs;
        // <<< E2
        if !frames.is_empty() && self.overland.hut.is_none() && !wood_legs {
            if !self.overland.over_noted {
                self.overland.over_noted = true;
                self.note(
                    tick,
                    "overland over: frames seen".to_owned(),
                    format!(
                        "{} frames on record, the nearest {:?}; {}",
                        frames.len(),
                        frames.first(),
                        self.overland_state(w, d, err)
                    ),
                );
            }
            return None;
        }
        // The hut: night, or hurt with a way to heal.
        if let Some(t) = self.overland_hut(w, &rules, feet, fix, tick) {
            return Some(t);
        }
        // A throw's walk point is reached at a leg's own reach, not the fix's `arrive` (24): a
        // spot moved 20 off counted as reached on the spot, and the throw waited on the same
        // canopy through four moves (race 45729721263 lane 0).
        if self.overland.way && d <= rules.leg_reach {
            if !self.overland.arrived {
                self.overland.arrived = true;
                self.note(
                    tick,
                    "overland at the throw's spot".to_owned(),
                    format!(
                        "the eyes' next reading here; {}",
                        self.overland_state(w, d, err)
                    ),
                );
            }
            return None;
        }
        if !self.overland.way && d <= rules.arrive {
            if !self.overland.arrived {
                self.overland.arrived = true;
                self.stronghold.at_fix = Some([fix[0].floor() as i32, fix[1].floor() as i32]);
                self.note(
                    tick,
                    "overland arrived at the fix".to_owned(),
                    format!(
                        "no frame seen; the search starts here; {}",
                        self.overland_state(w, d, err)
                    ),
                );
            }
            return None;
        }
        // The progress invariant over the whole way: the fix nearer by `progress_blocks` every
        // `progress_ticks` of walking (a hut's time is not walking: its end resets the mark).
        self.overland.mark = mark_walking(self.overland.mark, self.overland.restock.is_some());
        match self.overland.mark {
            None => self.overland.mark = Some((d, tick)),
            Some((best, _)) if d <= best - rules.progress_blocks => {
                self.overland.mark = Some((d, tick));
            }
            Some((best, at)) if tick.saturating_sub(at) > rules.progress_ticks => {
                self.overland.mark = Some((d, tick));
                self.overland_turn(
                    &rules,
                    feet,
                    tick,
                    &format!(
                        "the fix came {:.0} nearer in {} walking ticks (under {:.0})",
                        best - d,
                        rules.progress_ticks,
                        rules.progress_blocks
                    ),
                );
            }
            Some(_) => {}
        }
        // The nearest held (`hold_near`): race 50583617050 lane 1 came to 542 off the fix,
        // had its walks refused there, and took six legs of 128 at turns of 90 to 150 degrees:
        // 584, 652, 724, 823, 932, 1,040 off, and stayed over 1,000 off to the cap.
        let nearest = self.overland.nearest.map_or(d, |n| n.min(d));
        self.overland.nearest = Some(nearest);
        let hold = hold_for(rules.hold_near, rules.hold_share, nearest, rules.leg_min);
        let (drop, held) = hold_step(d, nearest, hold, self.overland.held);
        self.overland.held = held;
        if drop {
            let was = self.overland.turn;
            self.overland.turn = 0.0;
            self.overland.turns = 0;
            self.overland.leg = None;
            self.note(
                tick,
                "overland held: the turn dropped".to_owned(),
                format!(
                    "{d:.0} blocks to the fix, {:.0} over the nearest {nearest:.0} (hold {:.0}); \
                     turned {was:.0} before; straight to the fix again from {feet:?}",
                    d - nearest,
                    rules.hold_near
                ),
            );
        }
        // The leg in hand.
        if let Some(mut leg) = self.overland.leg.take() {
            let to = flat_d(feet, leg.target);
            if to + 1.0 < leg.best {
                leg.best = to;
                leg.best_at = tick;
            }
            if to <= rules.leg_reach {
                self.overland.turn = ease(self.overland.turn, rules.turn_deg);
                self.note(
                    tick,
                    format!("overland leg {} done", leg.n),
                    format!(
                        "in {} ticks at {feet:?}; {}",
                        tick.saturating_sub(leg.began),
                        self.overland_state(w, d, err)
                    ),
                );
            } else if tick.saturating_sub(leg.best_at) > rules.leg_stall_ticks
                || leg.tries >= rules.leg_tries
            {
                self.overland.stalls += 1;
                let why = format!(
                    "leg {} came no nearer than {:.0} to {:?} in {} ticks ({} walks)",
                    leg.n,
                    leg.best,
                    leg.target,
                    tick.saturating_sub(leg.best_at),
                    leg.tries
                );
                self.overland_turn(&rules, feet, tick, &why);
            } else if let Some(t) = self.overland_walk(w, &rules, &mut leg, tick) {
                self.overland.leg = Some(leg);
                return Some(t);
            } else if turn_held(
                rules.afloat_no_turn,
                w.body.is_some_and(|b| crate::in_water_now(w, &b)),
            ) {
                // The try is not the bearing's: given back, and the stall clock with it.
                leg.tries = leg.tries.saturating_sub(1);
                leg.best_at = tick;
                self.overland.afloat_holds += 1;
                if self.overland.afloat_holds == 1
                    || tick.saturating_sub(self.overland.afloat_noted) >= AFLOAT_NOTE_TICKS
                {
                    self.overland.afloat_noted = tick;
                    self.note(
                        tick,
                        "overland: no turn while afloat".to_owned(),
                        format!(
                            "leg {} has no walk to {:?} from the water at {feet:?}; the bearing \
                             is kept (turned {:.0}) and the leg held for the water escape; {} \
                             looks held in the run",
                            leg.n, leg.target, self.overland.turn, self.overland.afloat_holds
                        ),
                    );
                }
                self.overland.leg = Some(leg);
                return None;
            } else {
                self.overland.stalls += 1;
                self.overland_turn(
                    &rules,
                    feet,
                    tick,
                    &format!("leg {} has no walk to {:?}", leg.n, leg.target),
                );
            }
        }
        // The filler restock before a new leg (`filler_min`): race 50583617050 lane 1 began
        // leg 12 with 45 filler, laid 13 on a bridge over a lake (the keep is 32), and every
        // walk after was refused "0 to bridge" with 31 held, to the cap.
        if let Some(t) = self.overland_restock(w, &rules, feet, tick) {
            return Some(t);
        }
        // A new leg: a target on seen ground on the bearing (or the next travel point round an
        // ocean), the bearing turned for an ocean ahead.
        let (aim, aim_why) = match rules.around.get(self.overland.around_done) {
            Some(p) => {
                let p = [f64::from(p[0]), f64::from(p[1])];
                if (p[0] - here[0]).hypot(p[1] - here[1]) <= rules.arrive {
                    self.overland.around_done += 1;
                    self.note(
                        tick,
                        format!("overland travel point reached: {p:?}"),
                        "known geography round an ocean (Bridger's ruling)".to_owned(),
                    );
                    (fix, "the fix")
                } else {
                    (p, "a travel point round an ocean")
                }
            }
            None => (fix, "the fix"),
        };
        let aim_d = (aim[0] - here[0]).hypot(aim[1] - here[1]);
        let mut deg = bearing(here, aim) + self.overland.turn;
        let len = rules
            .leg_max
            .min(aim_d.round() as i32)
            .max(rules.leg_min.min(aim_d as i32));
        let len = held_len(len, self.overland.turn, rules.leg_min, rules.hold_near);
        let wet = water_run(w, feet, deg, len, rules.scan_step);
        // The far shore seen: across by boat instead of round (issue 73b), one made first from
        // the wood held when none is.
        let boats_on = self.table.as_ref().is_none_or(|t| t.boats.enabled);
        let cross_min = self.table.as_ref().map_or(0, |t| t.boats.cross_min);
        let crossing = (boats_on && wet >= rules.ocean_wide)
            .then(|| {
                let any = crate::boat_trip::crossing(w, feet, deg, crate::boat_trip::CROSS_REACH);
                let wide = crate::boat_trip::crossing_wide(
                    w,
                    feet,
                    deg,
                    crate::boat_trip::CROSS_REACH,
                    cross_min,
                );
                if any != wide
                    && let Some(c) = any
                {
                    self.overland.narrow += 1;
                    self.note(
                        tick,
                        format!(
                            "overland boat refused: water under {cross_min} wide at {:?}",
                            c.water
                        ),
                        format!(
                            "far bank {:?}; {} refused in the run; {}",
                            c.far,
                            self.overland.narrow,
                            match wide {
                                Some(far) => format!("the wider crossing at {:?} taken", far.water),
                                None => "no wider crossing seen".to_owned(),
                            }
                        ),
                    );
                }
                wide
            })
            .flatten();
        // No far shore seen: over open water on the line to the aim (`[boats] open_water`).
        let open_max = self.table.as_ref().map_or(0, |t| t.boats.open_water);
        let direct = bearing(here, aim);
        // Not toward a throw's spot when the throw is already due where the feet stand (it waits
        // on its drop's column, a foe or the night): race 50545102785 lane 0 landed 560 across,
        // throw 2 waited on a canopy, and the boat went back over the sea to the spot behind it.
        let due_here = self.overland.way && open_max > 0 && {
            let rules = self.eye_rules();
            crate::eyes::due(&rules, &self.eyes_known(w, &rules), here).is_some()
        };
        let open = (boats_on
            && open_max > 0
            && !due_here
            && crossing.is_none()
            && self.overland.open_trips < crate::boat_trip::OPEN_TRIPS_MAX)
            .then(|| {
                crate::boat_trip::open_crossing(
                    w,
                    feet,
                    direct,
                    crate::boat_trip::CROSS_REACH,
                    rules.ocean_wide,
                )
            })
            .flatten();
        if (crossing.is_some() || open.is_some())
            && crate::boat_trip::boat_held(w).is_none()
            && self.overland.boat_crafts < crate::boat_trip::CRAFTS_MAX
            && let Some(t) = self.boat_craft(
                w,
                tick,
                &format!("overland boat craft {}", self.overland.boat_crafts + 1),
                format!("an ocean ahead, {wet} blocks of water, the far shore seen, no boat held"),
            )
        {
            self.overland.boat_crafts += 1;
            self.overland.leg = None;
            return Some(t);
        }
        if let Some(c) = crossing
            && let Some(item) = crate::boat_trip::boat_held(w)
        {
            self.overland.oceans += 1;
            self.note(
                tick,
                format!("overland ocean ahead: {wet} blocks of water, by boat"),
                format!(
                    "{item:?} held; shore {:?}, water {:?}, far shore {:?}",
                    c.shore, c.water, c.far
                ),
            );
            return Some(Task::Boat(Box::new(crate::boat_trip::Trip::new(
                c.shore, c.water, c.far, tick,
            ))));
        }
        if let Some(c) = open
            && let Some(item) = crate::boat_trip::boat_held(w)
        {
            self.overland.oceans += 1;
            self.overland.open_trips += 1;
            self.note(
                tick,
                format!("overland ocean ahead: {wet} blocks of water, by boat over open water"),
                format!(
                    "{item:?} held; no far shore seen on the bearing {direct:.0}; shore {:?}, \
                     water {:?}, first far point {:?}; open trip {} of the way",
                    c.shore, c.water, c.far, self.overland.open_trips
                ),
            );
            return Some(Task::Boat(Box::new(crate::boat_trip::Trip::new_open(
                c.shore,
                c.water,
                c.far,
                aim,
                direct,
                f64::from(open_max),
                tick,
            ))));
        }
        if wet >= rules.ocean_wide {
            self.overland.oceans += 1;
            let left = land_on(w, feet, deg + 45.0, len, rules.scan_step);
            let right = land_on(w, feet, deg - 45.0, len, rules.scan_step);
            let side: f64 = if left > right {
                1.0
            } else if right > left {
                -1.0
            } else if self.overland.turn < 0.0 {
                // The fix's side: back toward the line to it.
                1.0
            } else {
                -1.0
            };
            self.overland.turn += side * 2.0 * rules.turn_deg;
            deg = bearing(here, aim) + self.overland.turn;
            self.note(
                tick,
                format!("overland ocean ahead: {wet} blocks of water"),
                format!(
                    "the shore followed: the bearing turned {} to {:.0} off the fix (land seen \
                     left {left}, right {right})",
                    if side > 0.0 { "left" } else { "right" },
                    self.overland.turn
                ),
            );
        }
        let target = leg_target(w, feet, deg, len, rules.leg_min, rules.scan_step).or_else(|| {
            // Nothing seen that far: the nearest seen ground on the bearing, never past the aim (a
            // throw's spot moved 20 off is not overshot by a 32-block leg).
            leg_target(
                w,
                feet,
                deg,
                (rules.leg_min / 2).min(len.max(rules.scan_step)),
                rules.scan_step,
                rules.scan_step / 2,
            )
        });
        let Some(target) = target else {
            self.overland_turn(
                &rules,
                feet,
                tick,
                &format!("no seen ground on the bearing {deg:.0} within {len}"),
            );
            self.retry_at = tick + crate::RETRY_TICKS;
            return Some(Task::Idle);
        };
        self.overland.legs += 1;
        let mut leg = OverLeg {
            n: self.overland.legs,
            from: feet,
            target,
            began: tick,
            best: flat_d(feet, target),
            best_at: tick,
            tries: 0,
        };
        self.note(
            tick,
            format!(
                "overland leg {}: {d:.0} blocks to the fix (err {err:.0}), health {:.1}, food {}, \
                 eyes {}",
                leg.n,
                w.player.health.unwrap_or(0.0),
                w.player.food.unwrap_or(0),
                crate::craft::count(w, ItemKind::EnderEye)
            ),
            format!(
                "toward {target:?} ({:.0} off) on the bearing {deg:.0} to {aim_why} (turned \
                 {:.0}); from {feet:?}, filler {}",
                flat_d(feet, target),
                self.overland.turn,
                path::bridge_blocks(w)
            ),
        );
        let t = self.overland_walk(w, &rules, &mut leg, tick);
        self.overland.leg = Some(leg);
        Some(t.unwrap_or(Task::Idle))
    }
    // <<< overland

    fn stronghold_frame_chunks(&self) -> i32 {
        self.table.as_ref().map_or(8, |t| t.stronghold.frame_chunks)
    }

    /// The leg's walk: a far walk to within `leg_reach` of its target that may bridge over water
    /// with `bridge_keep` held back and `bridge_max` at most. `None` with no route.
    fn overland_walk(
        &mut self,
        w: &World,
        rules: &OverlandRules,
        leg: &mut OverLeg,
        tick: u64,
    ) -> Option<Task> {
        leg.tries += 1;
        let goal = Goal::Plane {
            pos: leg.target,
            range: rules.leg_reach - 1.0,
        };
        let mut walk = Walk::far_to(leg.target, goal, tick);
        walk.more.keep = Some(rules.bridge_keep);
        walk.more.water = true;
        walk.more.wet_plants = rules.wet_plants;
        walk.more.air_drop = rules.bridge_air_drop;
        let ok = walk.route_now(w, tick);
        self.expanded += walk.expanded;
        let bridges = walk.bridges_ahead();
        // Boxed in where it stands (a hut built wider than its exit's one cell: race 45725479883
        // lane 1, 22 blocks, and every far walk died in 4 expansions from dawn to the cap): a
        // wall dug toward the leg's target, else on any side, at the head and the feet.
        if !ok
            && walk.expanded <= ENCLOSED_EXPANSIONS
            && let Some(t) = self.overland_dig_out(w, leg.target, tick)
        {
            return Some(t);
        }
        let held = crate::path::bridge_blocks(w);
        let short = rules.bridge_fits
            && ok
            && bridges > 0
            && !bridge_fits(held, rules.bridge_keep, bridges);
        if short {
            self.note(
                tick,
                format!("overland leg {} bridge refused: too few blocks", leg.n),
                format!(
                    "{bridges} to bridge with {held} held and {} kept back",
                    rules.bridge_keep
                ),
            );
        }
        // In a pocket: the search ran out of ground a few cells from the feet, and
        // `route_now` still says yes to its one or two cells (an explore's rule), so the walk
        // began, failed NoPath, and the refusals in a row never reached the tunnel.
        let pocketed = pocket(walk.route, walk.expanded, rules.pocket_expansions);
        if !ok || short || bridges > rules.bridge_max || pocketed {
            self.note(
                tick,
                format!("overland leg {} walk refused", leg.n),
                format!(
                    "{:?}, {bridges} to bridge (at most {}), {} expansions{}",
                    walk.route,
                    rules.bridge_max,
                    walk.expanded,
                    if pocketed {
                        "; a pocket: out of ground where it stands"
                    } else {
                        ""
                    }
                ),
            );
            // In a hollow with no walk out (race 45747459284 lane 0 fell in at (525, 57, -4) in a
            // fight and its far walks failed for 17,000 ticks, each failure backed off 6,400): the
            // leg by the tunnel, which digs its own way, after `TUNNEL_AFTER` refusals in a row.
            self.overland.walk_fails += 1;
            if self.overland.walk_fails >= TUNNEL_AFTER {
                let why = format!(
                    "{} far walks refused in a row at {:?}",
                    self.overland.walk_fails,
                    w.body.map(|b| path::stand_cell(w, b.pos))
                );
                if let Some(t) = self.tunnel_toward(w, leg.target, ("the overland leg", &why), tick)
                {
                    self.note(tick, format!("overland leg {} by tunnel", leg.n), why);
                    return Some(t);
                }
            }
            return None;
        }
        self.overland.walk_fails = 0;
        self.walks += 1;
        self.note(
            tick,
            format!("overland leg {} by far walk", leg.n),
            format!(
                "{:?}, {} cells, {bridges} to bridge over water, {} expansions; try {}",
                walk.route,
                walk.waypoints.as_ref().map_or(0, Vec::len),
                walk.expanded,
                leg.tries
            ),
        );
        Some(Task::Explore(walk))
    }

    /// The bearing turned `turn_deg` (alternating sides, toward the fix's side first), the leg
    /// ended, noted.
    /// The next craft toward a boat for an ocean ahead (issue 73b): planks from a log in the 2x2
    /// grid, else the boat at a table near, a held table placed, or one made; `None` with no
    /// wood (the overland turns round the ocean as before). Issue 73c's gate makes its boat here
    /// too; the note is `what`: how, for `why`.
    pub(crate) fn boat_craft(
        &mut self,
        w: &World,
        tick: u64,
        what: &str,
        why: String,
    ) -> Option<Task> {
        let (r, table) = crate::boat_trip::boat_recipe(w)?;
        let (task, how) = if !table {
            (
                Task::Craft(crate::craft::Craft::new(r, tick)),
                format!("{} in the grid", r.id),
            )
        } else if let Some(t) = self.near_block_within(
            w,
            BlockKind::CraftingTable,
            // Issue 73: a table in reach only. A remembered one 33 blocks off was taken and the
            // craft failed "Unopened" (race 47540819804, jungle: both boat crafts at a table).
            crate::arrival::TABLE_REACH,
            tick,
        ) {
            (
                Task::Craft(crate::craft::Craft::at_table(r, t, tick)),
                format!("{} at the table {t:?}", r.id),
            )
        } else if crate::craft::count(w, ItemKind::CraftingTable) > 0 {
            (
                Task::Place(crate::place::Place::new(BlockKind::CraftingTable, tick)?),
                format!("a table placed for {}", r.id),
            )
        } else {
            let make = crate::barter::table_recipe(w)?;
            (
                Task::Craft(crate::craft::Craft::new(make, tick)),
                format!("{} toward a table for {}", make.id, r.id),
            )
        };
        self.note(tick, format!("{what}: {how}"), why);
        Some(task)
    }

    /// The filler restock (`[overland] filler_min`): begun before a new leg with fewer bridge
    /// blocks held; a ground cell dug a call until `filler_to` are held, `RESTOCK_DIGS` are
    /// made or no cell is left; its start and its end are noted.
    fn overland_restock(
        &mut self,
        w: &World,
        rules: &OverlandRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        let filler = path::bridge_blocks(w);
        let (began, digs, from) = match self.overland.restock {
            Some(r) => r,
            None => {
                if rules.filler_min <= 0
                    || filler >= rules.filler_min
                    || self.overland.restocks >= RESTOCKS_MAX
                    || restock_ground(w, feet).is_empty()
                {
                    return None;
                }
                self.overland.restocks += 1;
                self.overland.restock_base = Some(feet);
                self.overland.restock_pit = None;
                self.note(
                    tick,
                    format!("overland filler restock {} begun", self.overland.restocks),
                    format!(
                        "{filler} bridge blocks held, under {}; dirt from the ground at {feet:?} \
                         up to {}",
                        rules.filler_min, rules.filler_to
                    ),
                );
                (tick, 0, filler)
            }
        };
        let base = self.overland.restock_base.unwrap_or(feet);
        // Into the first pit before the second dig: from there the rest are on the feet's level.
        if let Some((pit, false)) = self.overland.restock_pit
            && feet != pit
            && filler < rules.filler_to
        {
            self.overland.restock_pit = Some((pit, true));
            let mut walk = Walk::new(
                pit,
                Goal::Block { pos: pit },
                crate::walk::Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("overland filler restock: into the pit at {pit:?}"),
                    "the next digs are on the feet's level, their drops in reach".to_owned(),
                );
                return Some(Task::Explore(walk));
            }
        }
        let cell = (filler < rules.filler_to && digs < RESTOCK_DIGS)
            .then(|| restock_next(&restock_ground(w, base), feet))
            .flatten();
        let Some(c) = cell else {
            self.overland.restock = None;
            self.overland.restock_base = None;
            self.overland.restock_pit = None;
            self.note(
                tick,
                "overland filler restock over".to_owned(),
                format!(
                    "{filler} bridge blocks held (from {from}), {digs} digs in {} ticks",
                    tick.saturating_sub(began)
                ),
            );
            return None;
        };
        self.overland.restock = Some((began, digs + 1, from));
        if self.overland.restock_pit.is_none() {
            self.overland.restock_pit = Some((c, false));
        }
        Some(Task::Dig(crate::dig::Dig::new(w, c, tick)))
    }

    fn overland_turn(&mut self, rules: &OverlandRules, feet: Cell, tick: u64, why: &str) {
        self.overland.leg = None;
        self.overland.turns += 1;
        let side: i8 = if self.overland.side == 0 {
            if self.overland.turn > 0.0 { -1 } else { 1 }
        } else {
            -self.overland.side
        };
        self.overland.side = side;
        // Alternate widening: 30 one way, then 30 the other way past the line, and so on.
        let k = f64::from(self.overland.turns.div_ceil(2));
        self.overland.turn = (f64::from(side) * k * rules.turn_deg).clamp(-150.0, 150.0);
        self.note(
            tick,
            format!("overland turned {:.0} off the fix", self.overland.turn),
            format!(
                "{why}; at {feet:?}, turn {} of the way",
                self.overland.turns
            ),
        );
    }

    /// The hut, while due: night near or fallen, or health under the danger line with a way to
    /// heal. Built, waited in (eating is the always-row's; raw meat cooked when a furnace stands
    /// or is held), then opened on the bearing's side. `None` with no hut due or in hand.
    fn overland_hut(
        &mut self,
        w: &World,
        rules: &OverlandRules,
        feet: Cell,
        fix: [f64; 2],
        tick: u64,
    ) -> Option<Task> {
        let survival = self.table.as_ref().map(|t| t.survival.clone())?;
        let health = w.player.health.unwrap_or(20.0);
        let night = w
            .day_time()
            .is_some_and(|t| world::time::ticks_to_dusk(t) < crate::DUSK_MARGIN);
        let food_held = crate::eat::food_points(w, &survival) > 0;
        let heals = crate::can_heal(w.player.food, food_held);
        let hurt = health < survival.danger_health && heals;
        if self.overland.hut.is_none() {
            if !night && !hurt {
                return None;
            }
            let off = (f64::from(feet.0) - fix[0]).hypot(f64::from(feet.2) - fix[1]);
            if night_push(off, rules.night_push, hurt) && !self.overland.way {
                if self.overland.pushed_at == 0 || tick >= self.overland.pushed_at + 2400 {
                    self.overland.pushed_at = tick;
                    self.overland.pushes += 1;
                    self.note(
                        tick,
                        "overland: no hut tonight, the fix is near".to_owned(),
                        format!(
                            "{off:.0} blocks to the fix, within {:.0}; health {health:.1}; {} \
                             in the run",
                            rules.night_push, self.overland.pushes
                        ),
                    );
                }
                return None;
            }
            let why = if night { HutWhy::Night } else { HutWhy::Hurt };
            self.overland.huts += 1;
            self.overland.leg = None;
            self.overland.hut = Some(Hut {
                why,
                began: tick,
                health0: health,
                ..Hut::default()
            });
            self.note(
                tick,
                format!(
                    "overland hut {} ({})",
                    self.overland.huts,
                    match why {
                        HutWhy::Night => "night",
                        HutWhy::Hurt => "hurt: hut and eat",
                    }
                ),
                format!(
                    "at {feet:?}; day time {:?}, health {health:.1}, food {:?}, food held {}",
                    w.day_time(),
                    w.player.food,
                    food_held
                ),
            );
        }
        let mut hut = self.overland.hut.take()?;
        let task = self.overland_hut_step(w, rules, &mut hut, feet, fix, night, tick);
        if task.is_some() {
            self.overland.hut = Some(hut);
        } else {
            // The hut is over: the progress mark starts again (a hut's time is not walking).
            self.overland.mark = None;
        }
        task
    }

    #[allow(clippy::too_many_arguments)]
    fn overland_hut_step(
        &mut self,
        w: &World,
        rules: &OverlandRules,
        hut: &mut Hut,
        feet: Cell,
        fix: [f64; 2],
        night: bool,
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        // A furnace held and raw meat held: put down beside the body before the walls go up.
        let raw: i32 = RAW.iter().map(|k| crate::craft::count(w, *k)).sum();
        if !hut.closed
            && !hut.furnace_placed
            && raw > 0
            && crate::craft::count(w, ItemKind::Furnace) > 0
            && self.near_block(w, BlockKind::Furnace, tick).is_none()
        {
            hut.furnace_placed = true;
            if let Some(p) = crate::place::Place::new(BlockKind::Furnace, tick) {
                self.note(
                    tick,
                    "overland hut: furnace put down".to_owned(),
                    format!("{raw} raw meat held to cook"),
                );
                return Some(Task::Place(p));
            }
        }
        if !hut.closed {
            let next = crate::cover::hut_block(w, body.pos);
            // Junk blocks first (andesite, dirt, the Nether's soul soil: what would be dropped),
            // then the shelter's own; the hut is where junk goes, never a drop that comes back.
            let item = HUT_JUNK
                .iter()
                .chain(crate::SHELTER_BLOCKS.iter())
                .copied()
                .find(|k| crate::craft::count(w, *k) > 0);
            let end = match (item, next) {
                (_, None) => Some("hut closed"),
                (None, Some(_)) => Some("no block held for a hut"),
                _ if hut.blocks >= rules.hut_max => Some("hut given up"),
                _ => None,
            };
            if let Some(why) = end {
                hut.closed = true;
                self.note(
                    tick,
                    format!("overland {why} ({} blocks placed)", hut.blocks),
                    format!("at {feet:?}"),
                );
            } else if let Some((item, (cell, click, face))) = item.zip(next) {
                if w.window.is_some() && w.click.is_none() && self.acts.is_empty() {
                    self.acts.push(world::Act::CloseWindow);
                    return Some(Task::Idle);
                }
                if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() || tick < hut.at
                {
                    return Some(Task::Idle);
                }
                match crate::hold::toward(w, item) {
                    crate::hold::Hold::Held => {
                        hut.at = tick + crate::SHELTER_EVERY_TICKS;
                        hut.blocks += 1;
                        self.acts.push(world::Act::UseOn {
                            pos: BlockPos::new(click.0, click.1, click.2),
                            face,
                        });
                        self.note(
                            tick,
                            format!("overland hut block {} at {cell:?}", hut.blocks),
                            format!("on {click:?} face {face}"),
                        );
                    }
                    crate::hold::Hold::Act(a) => self.acts.push(a),
                    crate::hold::Hold::Wait => {}
                    crate::hold::Hold::Missing => hut.closed = true,
                }
                return Some(Task::Idle);
            }
        }
        // Inside: raw meat cooked at a furnace standing near, once a hut.
        if raw > 0 && !hut.cooked {
            hut.cooked = true;
            if let Some(t) = self.cook_held(w, tick) {
                return Some(t);
            }
        }
        // The wait: the night out, or the health back (`heal_to`, or `heal_ticks` at most).
        let health = w.player.health.unwrap_or(20.0);
        let waiting = match hut.why {
            HutWhy::Night => night,
            HutWhy::Hurt => {
                health < rules.heal_to && tick.saturating_sub(hut.began) < rules.heal_ticks
            }
        };
        if waiting && !hut.leaving {
            return Some(Task::Idle);
        }
        // Out: the wall on the bearing's side dug at the feet and the head.
        if !hut.leaving {
            hut.leaving = true;
            self.note(
                tick,
                "overland hut over".to_owned(),
                format!(
                    "after {} ticks; health {:.1} (from {:.1}), food {:?}, day time {:?}",
                    tick.saturating_sub(hut.began),
                    health,
                    hut.health0,
                    w.player.food,
                    w.day_time()
                ),
            );
        }
        let dir = crate::stronghold::axis_toward(
            feet,
            (fix[0].floor() as i32, feet.1, fix[1].floor() as i32),
        );
        for dy in [1, 0] {
            let c = (feet.0 + dir.0, feet.1 + dy, feet.2 + dir.1);
            let k = w.block_at(BlockPos::new(c.0, c.1, c.2));
            let solid = path::classify(w.state_at(BlockPos::new(c.0, c.1, c.2))) == Class::Solid;
            if solid && !crate::stairs::infested(k) && hut.out_digs < 4 {
                hut.out_digs += 1;
                return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
            }
        }
        None
    }
}

/// Junk a hut is built of before the shelter's own blocks: full blocks that do not fall (never
/// gravel or sand) and are not a plant's (never leaf litter), all on `[survival] junk` or
/// `[stronghold] junk`.
const HUT_JUNK: &[ItemKind] = &[
    ItemKind::Dirt,
    ItemKind::Andesite,
    ItemKind::Diorite,
    ItemKind::Granite,
    ItemKind::Tuff,
    ItemKind::Calcite,
    ItemKind::SmoothBasalt,
    ItemKind::SoulSoil,
    ItemKind::Basalt,
    ItemKind::WarpedWartBlock,
    ItemKind::NetherWartBlock,
];

/// Leg walks refused in a row before the leg goes by tunnel: two, the first may be a mob in the
/// way (the walk plans round it) or water past `bridge_max`.
pub const TUNNEL_AFTER: u32 = 2;

/// Whether a far walk's search ended in a pocket: it ran out of ground (`Status::None`: every
/// cell the bot can stand on from here was tried) within `limit` expansions. Race 50596724443
/// lane 1: on a peak at (-114, 119, -1379) 288 legs in a row were "by far walk (None, 1 to 4
/// cells, 2 to 9 expansions)", each failed NoPath at once, and the tunnel that leaves a hollow
/// (`TUNNEL_AFTER` refusals) was never asked: 16,820 ticks with no progress. 0: never.
pub fn pocket(route: Option<path::Status>, expanded: u64, limit: u64) -> bool {
    limit > 0 && route == Some(path::Status::None) && expanded <= limit
}

/// A far walk that dies within this many expansions is boxed in where it stands.
pub const ENCLOSED_EXPANSIONS: u64 = 8;

impl Plan {
    /// One wall cell dug out of an enclosure: on the axis toward `to` first, then the other three,
    /// the head's cell before the feet's; never a block a silverfish hides in, a liquid's
    /// neighbour or the furnace. `None` with none to dig (noted).
    pub(crate) fn overland_dig_out(&mut self, w: &World, to: Cell, tick: u64) -> Option<Task> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let first = crate::stronghold::axis_toward(feet, to);
        let dirs = [
            first,
            (-first.1, first.0),
            (first.1, -first.0),
            (-first.0, -first.1),
        ];
        for (dx, dz) in dirs {
            for dy in [1, 0] {
                let c = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                let p = BlockPos::new(c.0, c.1, c.2);
                let k = w.block_at(p);
                let solid = path::classify(w.state_at(p)) == Class::Solid;
                if solid
                    && !crate::stairs::infested(k)
                    && k != Some(BlockKind::Furnace)
                    && !self.refused_now(c, tick)
                {
                    self.note(
                        tick,
                        format!("overland dig out at {c:?}"),
                        format!("boxed in at {feet:?}: the far walk died within {ENCLOSED_EXPANSIONS} expansions"),
                    );
                    return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
                }
            }
        }
        None
    }
}

/// The turn eased back toward the line to the fix by `step` degrees.
fn ease(turn: f64, step: f64) -> f64 {
    if turn.abs() <= step {
        0.0
    } else {
        turn - step * turn.signum()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_night_near_the_fix_is_walked_through_only_when_asked() {
        // Ships off.
        assert!(OverlandRules::default().night_push <= 0.0);
        assert!(!night_push(150.0, 0.0, false));
        // On: within the reach and not hurt.
        assert!(night_push(150.0, 192.0, false));
        assert!(night_push(192.0, 192.0, false));
        assert!(!night_push(193.0, 192.0, false));
        assert!(!night_push(150.0, 192.0, true));
    }

    use super::*;

    #[test]
    fn a_bridge_longer_than_the_blocks_over_the_keep_does_not_fit() {
        // Race 50531312433: 50 held, 39 to bridge, 32 kept back.
        assert!(!bridge_fits(50, 32, 39));
        assert!(bridge_fits(50, 32, 18));
        assert!(!bridge_fits(50, 32, 19));
        assert!(bridge_fits(32, 32, 0));
    }

    #[test]
    fn a_pocket_is_a_search_out_of_ground_near_the_feet() {
        use path::Status;
        assert_eq!(OverlandRules::default().pocket_expansions, 0, "ships off");
        // Off: never.
        assert!(!pocket(Some(Status::None), 9, 0));
        // On: out of ground within the limit, and only that.
        assert!(pocket(Some(Status::None), 9, 64));
        assert!(pocket(Some(Status::None), 64, 64));
        assert!(
            !pocket(Some(Status::None), 65, 64),
            "a wide search is no pocket"
        );
        assert!(!pocket(Some(Status::Partial), 9, 64), "ended on its budget");
        assert!(!pocket(Some(Status::Found), 9, 64));
        assert!(!pocket(None, 0, 64));
    }

    #[test]
    fn bearings_and_ease() {
        assert!((bearing([0.0, 0.0], [10.0, 0.0])).abs() < 1e-9);
        assert!((bearing([0.0, 0.0], [0.0, 10.0]) - 90.0).abs() < 1e-9);
        assert!((ease(60.0, 30.0) - 30.0).abs() < 1e-9);
        assert!((ease(-20.0, 30.0)).abs() < 1e-9);
    }

    #[test]
    fn the_way_holds_the_nearest_it_came() {
        // Ships off: nothing dropped, every leg its length.
        assert!(OverlandRules::default().hold_near <= 0.0);
        assert_eq!(hold_step(1040.0, 542.0, 0.0, false), (false, false));
        // The share ships off and changes nothing; on, the hold tightens near the fix, never
        // under a sidestep, never over hold_near, and never where hold_near is off.
        assert!(OverlandRules::default().hold_share <= 0.0);
        assert!((hold_for(256.0, 0.0, 183.0, 64) - 256.0).abs() < 1e-9);
        assert!((hold_for(256.0, 0.5, 183.0, 64) - 91.5).abs() < 1e-9);
        assert!((hold_for(256.0, 0.5, 100.0, 64) - 64.0).abs() < 1e-9);
        assert!((hold_for(256.0, 0.5, 1400.0, 64) - 256.0).abs() < 1e-9);
        assert!(hold_for(0.0, 0.5, 183.0, 64) <= 0.0);
        // Race 50656613726 lane 0: 183 the nearest, 285 off: dropped at 92 over, not 256.
        let h = hold_for(256.0, 0.5, 183.0, 64);
        assert_eq!(hold_step(285.0, 183.0, h, false), (true, true));
        assert_eq!(hold_step(285.0, 183.0, 256.0, false), (false, false));
        assert_eq!(held_len(128, 150.0, 64, 0.0), 128);
        // On (race 50583617050 lane 1: nearest 542): within the hold nothing; 256 over it the
        // turn is dropped once; not again while still out; given up within half the hold.
        assert_eq!(hold_step(724.0, 542.0, 256.0, false), (false, false));
        assert_eq!(hold_step(823.0, 542.0, 256.0, false), (true, true));
        assert_eq!(hold_step(932.0, 542.0, 256.0, true), (false, true));
        assert_eq!(hold_step(700.0, 542.0, 256.0, true), (false, true));
        assert_eq!(hold_step(660.0, 542.0, 256.0, true), (false, false));
        // A leg turned past 90 degrees is a sidestep; one turned less keeps its length.
        assert_eq!(held_len(128, 120.0, 64, 256.0), 64);
        assert_eq!(held_len(128, -150.0, 64, 256.0), 64);
        assert_eq!(held_len(128, 90.0, 64, 256.0), 128);
        assert_eq!(held_len(40, 150.0, 64, 256.0), 40);
    }

    #[test]
    fn the_filler_restock_ships_off_and_digs_only_safe_ground() {
        let r = OverlandRules::default();
        assert_eq!(r.filler_min, 0);
        assert!(r.filler_to > 0);
        let (grass, dirt) = (Some(BlockKind::GrassBlock), Some(BlockKind::Dirt));
        // Grass or dirt, open over it, solid under it, dry beside it.
        assert!(restock_ok(grass, Class::Clear, Class::Solid, false));
        assert!(restock_ok(dirt, Class::Clear, Class::Solid, false));
        // Not stone (a pickaxe's use), not sand, not an unloaded cell.
        assert!(!restock_ok(
            Some(BlockKind::Stone),
            Class::Clear,
            Class::Solid,
            false
        ));
        assert!(!restock_ok(
            Some(BlockKind::Sand),
            Class::Clear,
            Class::Solid,
            false
        ));
        assert!(!restock_ok(None, Class::Clear, Class::Solid, false));
        // Not under a block or water, not over a cave, not beside water or lava.
        assert!(!restock_ok(grass, Class::Solid, Class::Solid, false));
        assert!(!restock_ok(dirt, Class::Water, Class::Solid, false));
        assert!(!restock_ok(dirt, Class::Clear, Class::Clear, false));
        assert!(!restock_ok(grass, Class::Clear, Class::Solid, true));
        // The next cell is the nearest to the feet, wherever the restock began.
        let cells = [(3, 63, 0), (1, 63, 0), (-2, 63, 1)];
        assert_eq!(restock_next(&cells, (0, 64, 0)), Some((1, 63, 0)));
        assert_eq!(restock_next(&cells, (-1, 63, 1)), Some((-2, 63, 1)));
        assert_eq!(restock_next(&[], (0, 64, 0)), None);
        // Driven off the pit: no cell in reach, the restock ends.
        assert_eq!(restock_next(&[(-198, 93, -1657)], (-224, 74, -1610)), None);
        assert_eq!(restock_next(&cells, (0, 70, 0)), None);
        assert_eq!(restock_next(&cells, (9, 64, 0)), None);
        // A restock's ticks are not walking: no mark is held through one.
        assert_eq!(mark_walking(Some((300.0, 50_000)), true), None);
        assert_eq!(
            mark_walking(Some((300.0, 50_000)), false),
            Some((300.0, 50_000))
        );
        assert_eq!(mark_walking(None, false), None);
    }

    #[test]
    fn a_leg_refused_afloat_turns_no_bearing_only_when_asked() {
        assert!(!OverlandRules::default().afloat_no_turn, "ships off");
        assert!(!turn_held(false, true), "off: a turn, as before");
        assert!(!turn_held(false, false));
        assert!(
            !turn_held(true, false),
            "on dry ground a refused leg still turns"
        );
        assert!(turn_held(true, true));
    }
}
