//! Sight (gen-xray, brain/ruststeve/decisions/strict-no-xray.md): which cells the bot could have
//! seen, judged from the cells the server sent. "Exposed" means seen: a cell is seen only when a
//! `Source` admits it, never because some neighbour is air (the air of a pocket sealed in rock is
//! open to its own neighbours, and counted as seen was X-ray).
//!
//! - **Ray**: a ray from the eye to the cell's centre through the world's actual cells, stopping
//!   at the first cell that blocks sight (`passes`); the cell it stops in shows its face. Within
//!   `RANGE` (the view distance).
//! - **Flood**: the cell's open side joined to the eye's cell through open cells, best-first, at
//!   most `BUDGET` cells (a face round a corner of the bot's own tunnel or cave).
//! - **Walked**: the cell is on the bot's trail (`Trail`): stood in or beside, or reached by a
//!   ray before. A bot shut in its bunker under the End's floor still knows the floor it walked
//!   over and looked at.
//!
//! Pure: every cell arrives through a lookup the caller passes (`At`). The ray traversal is a
//! copy of `plan::scoop::ray_cells` (plan depends on memory, not the other way); a plan test
//! holds the two copies to the same cells on the same rays.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use data::BlockKind;
use data::generated::shapes::collision;
use data::generated::tags::block_tag;
use data::types::Collision;

use crate::Cell;

/// The cells the server sent: a block state by cell, `None` where nothing is loaded.
pub type At<'a> = &'a dyn Fn(Cell) -> Option<u32>;

/// config/seen.toml `[sight] range`: the farthest a ray sees, in blocks. The view distance of
/// the race servers (config/race.toml `view_distance = 8` chunk columns, 128 blocks): nothing past
/// it is sent.
pub const RANGE: f64 = 128.0;
/// config/seen.toml `[sight] budget`: cells one flood takes before it answers "unseen".
pub const BUDGET: usize = 512;
/// config/seen.toml `[sight] rays`: rays one judgement of a block may cast (its centre and up to
/// six open faces, and one spare).
pub const RAYS: usize = 8;
/// config/seen.toml `[sight] flood_near`: blocks (taxicab, to the eye's cell) past which the
/// world's recording does not flood (a best-first flood takes at least as many cells as the
/// distance, so a far one spends its budget for nothing).
pub const FLOOD_NEAR: i32 = 24;
/// config/seen.toml `[look] every`: world ticks between the world's looks round (vanilla's
/// once-a-second rhythm, the status packet's 20 ticks).
pub const LOOK_EVERY: u64 = 20;
/// config/seen.toml `[look] fan`: rays one look round casts out to `RANGE`.
pub const FAN: usize = 512;
/// config/seen.toml `[look] near`: blocks round the eye whose every cell one look round casts a
/// ray to (the reach of 4.5 and a stand's width more).
pub const NEAR: i32 = 6;
/// config/seen.toml `[look] load_rays`: rays the world's recording may cast in one tick when
/// columns arrive or blocks change; past it a cell waits for a look round.
pub const LOAD_RAYS: usize = 4096;
/// config/seen.toml `[look] pending_per_column`: faces no source saw when judged, kept a chunk
/// column to judge again at each look (a forest column's logs, a valley's sign faces).
pub const PENDING_PER_COLUMN: usize = 256;
/// config/seen.toml `[look] pending_per_look`: pending faces one look round judges again,
/// nearest first.
pub const PENDING_PER_LOOK: usize = 256;
/// config/seen.toml `[look] pending_floods`: of those, the nearest that may flood too.
pub const PENDING_FLOODS: usize = 16;
/// config/seen.toml `[look] signs_pending_per_column`: biome-sign faces kept pending a column, a
/// whole floor layer, so the look keeps the nearest seen (memory keeps 64 a kind, `SIGNS_KEPT`).
pub const SIGNS_PENDING_PER_COLUMN: usize = 256;
/// config/seen.toml `[look] signs_pending_per_look`: sign faces one look judges again, by ray.
pub const SIGNS_PENDING_PER_LOOK: usize = 256;
/// config/seen.toml `[look] sources_pending_per_look`, `sources_pending_floods`: fluid-source
/// faces one look judges again, and the nearest of them that may flood.
pub const SOURCES_PENDING_PER_LOOK: usize = 128;
pub const SOURCES_PENDING_FLOODS: usize = 8;

/// The pending lists, by kind of cell (closed). A lava sea's sources and a valley's sign
/// faces each wait on their own, so neither crowds out a fortress's bricks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Watched,
    Source,
    Sign,
}

impl Pending {
    /// Faces kept a chunk column.
    pub fn per_column(self) -> usize {
        match self {
            Pending::Watched | Pending::Source => PENDING_PER_COLUMN,
            Pending::Sign => SIGNS_PENDING_PER_COLUMN,
        }
    }

    /// Faces one look round judges again, nearest first.
    pub fn per_look(self) -> usize {
        match self {
            Pending::Watched => PENDING_PER_LOOK,
            Pending::Source => SOURCES_PENDING_PER_LOOK,
            Pending::Sign => SIGNS_PENDING_PER_LOOK,
        }
    }

    /// Of those, the nearest that may flood too.
    pub fn floods(self) -> usize {
        match self {
            Pending::Watched => PENDING_FLOODS,
            Pending::Source => SOURCES_PENDING_FLOODS,
            Pending::Sign => 0,
        }
    }
}

/// config/seen.toml `[look] max_xz`, `max_y`: an eye past these has no sight (a body thrown
/// out of the world by bad data): vanilla's world border (29,999,984, `WorldBorder`) and its
/// build range (`DimensionType` y from -2,032 to 2,031).
pub const MAX_XZ: f64 = 29_999_984.0;
pub const MAX_Y: f64 = 2_032.0;

/// Whether an eye is in the world's bounds (`MAX_XZ`, `MAX_Y`), with room for a look's range.
pub fn in_bounds(eye: [f64; 3]) -> bool {
    eye.iter().all(|v| v.is_finite())
        && eye[0].abs() <= MAX_XZ
        && eye[2].abs() <= MAX_XZ
        && eye[1].abs() <= MAX_Y
}
/// config/seen.toml `[trail] per_column`: trail cells kept per chunk column and record (walked,
/// rayed), the first ones: the trail stays a small record however long the run.
pub const TRAIL_PER_COLUMN: usize = 1024;

/// What admitted a cell as seen. Closed: match with no wildcard arm.
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum Source {
    /// On the trail: stood in or beside, or a ray's before.
    Walked,
    /// A ray from the eye now.
    Ray,
    /// The eye's flood now.
    Flood,
}

/// Cells admitted, by source: the run's count note reads it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Admitted {
    pub flood: u64,
    pub ray: u64,
    pub walked: u64,
}

impl Admitted {
    pub fn add(&mut self, s: Source) {
        match s {
            Source::Walked => self.walked += 1,
            Source::Ray => self.ray += 1,
            Source::Flood => self.flood += 1,
        }
    }

    /// Each count less `base`'s (a run resumed from a snapshot counts from its own start).
    pub fn since(&self, base: &Admitted) -> Admitted {
        Admitted {
            flood: self.flood.saturating_sub(base.flood),
            ray: self.ray.saturating_sub(base.ray),
            walked: self.walked.saturating_sub(base.walked),
        }
    }
}

/// Whether sight passes through a block state, as a player's would in vanilla: loaded, and
/// either with no collision shape (air, water, plants: the jar's collision table, datagen
/// `shapes::collision`) but not lava, or in a see-through tag (`SEE_THROUGH`: leaves, glass; a
/// player sees a trunk through its leaves and ore at a lake's bottom). Lava stops it (a player
/// sees its surface, nothing under it). Everything else stops it. Datagen exports no occlusion
/// flag (`canOcclude` is not in the jar's reports), so the see-through blocks come from the
/// game's own tags, never a hand list. `plan::scoop::exact_ray` is the reach of a hand instead:
/// leaves and glass stop it and lava does not (`clear`).
pub fn passes(state: Option<u32>) -> bool {
    let Some(kind) = state.and_then(data::block_of_state) else {
        return false;
    };
    if kind == BlockKind::Lava {
        return false;
    }
    collision(kind).is_some_and(|c| c == Collision::Empty || see_through(kind))
}

/// config/seen.toml `[sight] see_through`: the vanilla block tags (data/minecraft/tags/block,
/// datagen `tags::BLOCK_TAGS`) whose blocks sight passes though they have a shape: `leaves` (every
/// leaves block) and `impermeable` (glass, stained and tinted glass, barrier).
pub const SEE_THROUGH: [&str; 2] = ["leaves", "impermeable"];

/// Whether `kind` is in one of the `SEE_THROUGH` tags.
pub fn see_through(kind: BlockKind) -> bool {
    SEE_THROUGH
        .iter()
        .any(|t| block_tag(t).is_some_and(|blocks| blocks.contains(&kind)))
}

/// Whether the flood runs through a block state: loaded and no full cube (air, water, a slab).
pub fn open(state: Option<u32>) -> bool {
    state
        .and_then(data::block_of_state)
        .and_then(collision)
        .is_some_and(|c| c != Collision::Full)
}

/// Whether the flood runs on through a block state: `open`, and not lava. Lava has no
/// collision shape, so `open` takes it, but sight stops at it (`passes`): a flood through lava
/// joined bricks behind a lava wall to the eye through a crack (fix-flood-lava;
/// crates/bot/tests/tunnel.rs `bricks_seen_only_through_lava_are_unseen_and_unplanned`, failed
/// once a search walked the surface within the flood's reach).
pub fn floods(state: Option<u32>) -> bool {
    open(state) && state.and_then(data::block_of_state) != Some(BlockKind::Lava)
}

/// The centre of a cell.
pub fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

/// The cell a point is in.
pub fn cell_of(p: [f64; 3]) -> Cell {
    (
        p[0].floor() as i32,
        p[1].floor() as i32,
        p[2].floor() as i32,
    )
}

/// Every cell the segment `from` to `to` enters, in order, the first excluded, at most `max`
/// (exact voxel traversal, Amanatides and Woo): `plan::scoop::ray_cells`, its cap a parameter.
pub fn ray_cells(from: [f64; 3], to: [f64; 3], max: usize) -> Vec<Cell> {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let mut c = [
        from[0].floor() as i32,
        from[1].floor() as i32,
        from[2].floor() as i32,
    ];
    let last = [
        to[0].floor() as i32,
        to[1].floor() as i32,
        to[2].floor() as i32,
    ];
    let step = d.map(|v| {
        if v > 0.0 {
            1
        } else if v < 0.0 {
            -1
        } else {
            0
        }
    });
    let mut t_max = [0.0f64; 3];
    let mut t_delta = [f64::INFINITY; 3];
    for i in 0..3 {
        if step[i] == 0 {
            t_max[i] = f64::INFINITY;
        } else {
            let edge = if step[i] > 0 {
                f64::from(c[i]) + 1.0
            } else {
                f64::from(c[i])
            };
            t_max[i] = (edge - from[i]) / d[i];
            t_delta[i] = (1.0 / d[i]).abs();
        }
    }
    let mut out = Vec::new();
    for _ in 0..max {
        if c == last {
            break;
        }
        let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
            0
        } else if t_max[1] <= t_max[2] {
            1
        } else {
            2
        };
        if t_max[axis] > 1.0 {
            break;
        }
        c[axis] = c[axis].saturating_add(step[axis]);
        t_max[axis] += t_delta[axis];
        out.push((c[0], c[1], c[2]));
    }
    out
}

/// The taxicab distance between two cells, in `i64` (no overflow at the world's edge).
pub fn taxicab(a: Cell, b: Cell) -> i64 {
    (i64::from(a.0) - i64::from(b.0)).abs()
        + (i64::from(a.1) - i64::from(b.1)).abs()
        + (i64::from(a.2) - i64::from(b.2)).abs()
}

/// The most cells a segment from cell `a` to cell `b` can enter: their taxicab distance.
fn most_cells(a: Cell, b: Cell) -> usize {
    usize::try_from(taxicab(a, b)).unwrap_or(usize::MAX)
}

/// Every cell the segment enters before `target` passes sight (`passes`), with its traversal
/// capped at `max` cells like `plan::scoop::exact_ray`'s. The two agree on air and rock; they
/// part on leaves and glass (sight passes, the scoop's ray stops) and lava (the reverse).
pub fn clear(at: At, from: [f64; 3], to: [f64; 3], target: Cell, max: usize) -> bool {
    ray_cells(from, to, max)
        .into_iter()
        .all(|c| c == target || passes(at(c)))
}

/// Whether a ray from `eye` to `to` (a point in `target`) reaches `target`: within `RANGE`, every
/// cell it enters before `target` passes sight.
fn reaches(at: At, eye: [f64; 3], to: [f64; 3], target: Cell) -> bool {
    let d2: f64 = (0..3).map(|i| (to[i] - eye[i]).powi(2)).sum();
    if d2 > RANGE * RANGE {
        return false;
    }
    let from = cell_of(eye);
    if from == target {
        return true;
    }
    for c in ray_cells(eye, to, most_cells(from, target) + 1) {
        if c == target {
            return true;
        }
        if !passes(at(c)) {
            return false;
        }
    }
    false
}

/// How far past a face a face ray aims, into the open cell beside it: the ray ends in that cell,
/// a hair from the face, so the face is what it sees.
const FACE_HAIR: f64 = 0.001;

/// Whether a face of the block at `c` is in sight: a ray from `eye` to a point a hair outside
/// one of its faces that look toward the eye, into the cell there, every cell on the way passing
/// sight and that one too. A flat floor is seen this way out to the range (a ray to a floor
/// block's centre crosses the floor nearer in first). At most `rays` faces are tried.
pub fn face_ray(at: At, eye: [f64; 3], c: Cell, rays: usize) -> bool {
    let mid = centre(c);
    crate::neighbours(c)
        .into_iter()
        .filter(|n| {
            let d = [n.0 - c.0, n.1 - c.1, n.2 - c.2];
            (0..3).any(|i| d[i] != 0 && f64::from(d[i]) * (eye[i] - mid[i]) > 0.5)
        })
        .filter(|n| passes(at(*n)))
        .take(rays)
        .any(|n| {
            let d = [n.0 - c.0, n.1 - c.1, n.2 - c.2];
            let to = [
                mid[0] + f64::from(d[0]) * (0.5 + FACE_HAIR),
                mid[1] + f64::from(d[1]) * (0.5 + FACE_HAIR),
                mid[2] + f64::from(d[2]) * (0.5 + FACE_HAIR),
            ];
            reaches(at, eye, to, n)
        })
}

/// Whether a ray from `eye` to the centre of `target` reaches it: within `RANGE`, every cell it
/// enters before `target` passes sight. The ray stops at the first cell that blocks; `target`
/// may be that cell (its face toward the eye is what is seen) or an open one.
pub fn ray(at: At, eye: [f64; 3], target: Cell) -> bool {
    reaches(at, eye, centre(target), target)
}

/// Whether any of `from` (open cells) is joined to one of `goals` (the eye's and the feet's
/// cells) through open cells, best-first by distance to the nearest goal, at most `BUDGET` cells
/// taken. A search that runs out answers "unseen": a cost cut sees less, never more.
pub fn flood(at: At, goals: &[Cell], from: &[Cell]) -> bool {
    if goals.is_empty() {
        return false;
    }
    let h = |c: Cell| goals.iter().map(|g| taxicab(*g, c)).min().unwrap_or(0);
    let mut seen: BTreeSet<Cell> = BTreeSet::new();
    let mut heap: BinaryHeap<Reverse<(i64, Cell)>> = BinaryHeap::new();
    for c in from.iter().copied().filter(|c| open(at(*c))) {
        if seen.insert(c) {
            heap.push(Reverse((h(c), c)));
        }
    }
    let mut taken = 0;
    while let Some(Reverse((d, c))) = heap.pop() {
        if d == 0 {
            return true;
        }
        taken += 1;
        if taken > BUDGET {
            return false;
        }
        for n in crate::neighbours(c) {
            if !seen.contains(&n) && floods(at(n)) {
                seen.insert(n);
                heap.push(Reverse((h(n), n)));
            }
        }
    }
    false
}

/// The trail (accreted to `Memory`, gen-xray): cells the bot stood in or beside (`walked`) and
/// cells its rays reached (`rayed`), by dimension and chunk column, at most `TRAIL_PER_COLUMN`
/// each, the first ones. Never shortened.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    #[serde(default)]
    walked: Record,
    #[serde(default)]
    rayed: Record,
}

/// Cells by dimension, then chunk column (looked up by `&str` with no allocation: the seen rule
/// asks it for every cell it judges).
type Record = BTreeMap<String, BTreeMap<(i32, i32), BTreeSet<Cell>>>;

fn keep(record: &mut Record, dimension: &str, c: Cell) -> bool {
    if !record.contains_key(dimension) {
        record.insert(dimension.to_owned(), BTreeMap::new());
    }
    let Some(columns) = record.get_mut(dimension) else {
        return false;
    };
    let set = columns.entry((c.0 >> 4, c.2 >> 4)).or_default();
    if set.len() >= TRAIL_PER_COLUMN {
        return false;
    }
    set.insert(c)
}

fn holds(record: &Record, dimension: &str, c: Cell) -> bool {
    record
        .get(dimension)
        .and_then(|columns| columns.get(&(c.0 >> 4, c.2 >> 4)))
        .is_some_and(|s| s.contains(&c))
}

/// The cells a body whose feet are in `feet` stands in or beside: the feet and the head, the
/// floor under them and the cell over the head, and the four cells round the feet and the head.
pub fn beside(feet: Cell) -> [Cell; 12] {
    let (x, y, z) = feet;
    let (xp, xm, zp, zm) = (
        x.saturating_add(1),
        x.saturating_sub(1),
        z.saturating_add(1),
        z.saturating_sub(1),
    );
    let (up, down, top) = (
        y.saturating_add(1),
        y.saturating_sub(1),
        y.saturating_add(2),
    );
    [
        (x, y, z),
        (x, up, z),
        (x, down, z),
        (x, top, z),
        (xp, y, z),
        (xm, y, z),
        (x, y, zp),
        (x, y, zm),
        (xp, up, z),
        (xm, up, z),
        (x, up, zp),
        (x, up, zm),
    ]
}

impl Trail {
    /// The body's feet in `feet`: the cells it stands in or beside (`beside`) go on the walked
    /// record. Returns the ones that were new.
    pub fn walk(&mut self, dimension: &str, feet: Cell) -> Vec<Cell> {
        beside(feet)
            .into_iter()
            .filter(|c| keep(&mut self.walked, dimension, *c))
            .collect()
    }

    /// A cell a ray reached; returns whether it was new.
    pub fn ray_hit(&mut self, dimension: &str, c: Cell) -> bool {
        keep(&mut self.rayed, dimension, c)
    }

    pub fn walked(&self, dimension: &str, c: Cell) -> bool {
        holds(&self.walked, dimension, c)
    }

    pub fn rayed(&self, dimension: &str, c: Cell) -> bool {
        holds(&self.rayed, dimension, c)
    }

    /// The chunk columns with a walked cell in `dimension`, in key order (fx-late, seeds wall 1:
    /// the walk out for animals heads for ground not yet walked).
    pub fn walked_columns(&self, dimension: &str) -> Vec<(i32, i32)> {
        self.walked
            .get(dimension)
            .map(|columns| {
                columns
                    .iter()
                    .filter(|(_, s)| !s.is_empty())
                    .map(|(k, _)| *k)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether `c` is on the trail, either record.
    pub fn holds(&self, dimension: &str, c: Cell) -> bool {
        self.walked(dimension, c) || self.rayed(dimension, c)
    }

    /// Cells on the walked and the rayed records, all dimensions.
    pub fn len(&self) -> (usize, usize) {
        let count = |r: &Record| -> usize {
            r.values()
                .flat_map(|columns| columns.values())
                .map(BTreeSet::len)
                .sum()
        };
        (count(&self.walked), count(&self.rayed))
    }

    pub fn is_empty(&self) -> bool {
        self.walked.is_empty() && self.rayed.is_empty()
    }
}

/// The bot's eye for a judgement: where it is, its flood's goals (the eye's and the feet's
/// cells), and its trail in the current dimension.
pub struct Eye<'a> {
    pub at: At<'a>,
    pub eye: [f64; 3],
    pub goals: [Cell; 2],
    pub trail: &'a Trail,
    pub dimension: &'a str,
    /// Whether rays may be cast (the world's recording spends a budget a tick: `LOAD_RAYS`).
    pub rays: bool,
    /// Whether the flood may be tried (the world's recording skips a far one: `FLOOD_NEAR`).
    pub flood: bool,
}

/// Which source admits the cell `c` as seen, if any, cheapest first: `c` or an open face of it on
/// the trail; a ray from the eye to `c`'s centre, then to its faces toward the eye (at most `RAYS`
/// in all, `face_ray`); the
/// eye's flood from its open faces (and from `c` when it is open). A cell with no open face and
/// out of every ray is never seen.
pub fn admit(e: &Eye, c: Cell) -> Option<Source> {
    let faces: Vec<Cell> = crate::neighbours(c)
        .into_iter()
        .filter(|n| open((e.at)(*n)))
        .collect();
    let mine = open((e.at)(c));
    if e.trail.walked(e.dimension, c) || faces.iter().any(|n| e.trail.walked(e.dimension, *n)) {
        return Some(Source::Walked);
    }
    if e.trail.rayed(e.dimension, c) || faces.iter().any(|n| e.trail.rayed(e.dimension, *n)) {
        return Some(Source::Walked);
    }
    if e.rays && (ray(e.at, e.eye, c) || face_ray(e.at, e.eye, c, RAYS.saturating_sub(1))) {
        return Some(Source::Ray);
    }
    if e.flood {
        // A face open only to lava is not a way in for the flood; the cell itself (a lava
        // pool's) is.
        let mut from: Vec<Cell> = faces.into_iter().filter(|n| floods((e.at)(*n))).collect();
        if mine {
            from.push(c);
        }
        if flood(e.at, &e.goals, &from) {
            return Some(Source::Flood);
        }
    }
    None
}

/// The directions of a look round's fan: `n` points on the unit sphere (a Fibonacci lattice),
/// turned by the golden angle times `turn` so that looks in turn fill in between each other.
pub fn fan(n: usize, turn: u64) -> Vec<[f64; 3]> {
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    let offset = golden * (turn % 1024) as f64;
    let n = n.max(1);
    (0..n)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = golden * i as f64 + offset;
            [r * a.cos(), y, r * a.sin()]
        })
        .collect()
}

/// One ray of a look round from `eye` along `dir`, out to `RANGE`: the cells it passed (sight
/// went through them) and the cell that stopped it, if one did.
pub fn cast(at: At, eye: [f64; 3], dir: [f64; 3]) -> (Vec<Cell>, Option<Cell>) {
    let to = [
        eye[0] + dir[0] * RANGE,
        eye[1] + dir[1] * RANGE,
        eye[2] + dir[2] * RANGE,
    ];
    let max = most_cells(cell_of(eye), cell_of(to)) + 1;
    let mut passed = Vec::new();
    for c in ray_cells(eye, to, max) {
        let s = at(c);
        if s.is_none() {
            // Out of the loaded world: nothing is seen there.
            return (passed, None);
        }
        if !passes(s) {
            return (passed, Some(c));
        }
        passed.push(c);
    }
    (passed, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::BlockKind;

    fn state(k: BlockKind) -> u32 {
        k.info().map(|i| i.default_state).unwrap_or(0)
    }

    /// Stone below y 64, air from 64 up, loaded for |x|, |z| <= 40 and y in 0..=127; `extra`
    /// cells override.
    fn world(extra: &BTreeMap<Cell, BlockKind>) -> impl Fn(Cell) -> Option<u32> + '_ {
        move |c: Cell| {
            if c.0.abs() > 40 || c.2.abs() > 40 || !(0..=127).contains(&c.1) {
                return None;
            }
            if let Some(k) = extra.get(&c) {
                return Some(state(*k));
            }
            Some(state(if c.1 < 64 {
                BlockKind::Stone
            } else {
                BlockKind::Air
            }))
        }
    }

    fn eye_at(feet: Cell) -> [f64; 3] {
        [
            f64::from(feet.0) + 0.5,
            f64::from(feet.1) + 1.62,
            f64::from(feet.2) + 0.5,
        ]
    }

    #[test]
    fn a_ray_shows_the_face_it_stops_on_and_nothing_behind() {
        let extra = BTreeMap::new();
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        // The ground ten off: its top face is in sight, though a ray to its centre crosses the
        // floor nearer in.
        assert!(face_ray(&at, eye, (10, 63, 0), RAYS));
        assert!(!ray(&at, eye, (10, 63, 0)));
        // The block under it: behind the face, never.
        assert!(!face_ray(&at, eye, (10, 62, 0), RAYS));
        // The air over it: in sight.
        assert!(ray(&at, eye, (10, 64, 0)));
    }

    #[test]
    fn leaves_glass_and_water_pass_sight_and_lava_and_rock_stop_it() {
        assert!(passes(Some(state(BlockKind::OakLeaves))));
        assert!(passes(Some(state(BlockKind::Glass))));
        assert!(passes(Some(state(BlockKind::Water))));
        assert!(passes(Some(state(BlockKind::Air))));
        assert!(!passes(Some(state(BlockKind::Lava))));
        assert!(!passes(Some(state(BlockKind::Stone))));
        assert!(!passes(Some(state(BlockKind::OakLog))));
        assert!(!passes(None));
    }

    /// A log five off at eye height, behind a wall (x 4, y 64 to 67, z -1 to 1) of `wall`.
    fn log_behind(wall: BlockKind) -> BTreeMap<Cell, BlockKind> {
        let mut extra = BTreeMap::new();
        extra.insert((5, 65, 0), BlockKind::OakLog);
        for y in 64..=67 {
            for z in -1..=1 {
                extra.insert((4, y, z), wall);
            }
        }
        extra
    }

    #[test]
    fn a_log_behind_leaves_is_seen() {
        let extra = log_behind(BlockKind::OakLeaves);
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        assert!(ray(&at, eye, (5, 65, 0)));
    }

    #[test]
    fn a_log_behind_a_solid_block_is_unseen() {
        let extra = log_behind(BlockKind::Stone);
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        assert!(!ray(&at, eye, (5, 65, 0)));
        assert!(!face_ray(&at, eye, (5, 65, 0), RAYS));
    }

    /// A pool of `fluid` (x 1 to 8, y 61 to 63, z -2 to 2) cut in the ground, an iron ore under
    /// its floor at (5, 60, 0).
    fn ore_under(fluid: BlockKind) -> BTreeMap<Cell, BlockKind> {
        let mut extra = BTreeMap::new();
        for x in 1..=8 {
            for y in 61..=63 {
                for z in -2..=2 {
                    extra.insert((x, y, z), fluid);
                }
            }
        }
        extra.insert((5, 60, 0), BlockKind::IronOre);
        extra
    }

    #[test]
    fn ore_at_a_lake_bottom_is_seen_through_the_water() {
        let extra = ore_under(BlockKind::Water);
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        assert!(face_ray(&at, eye, (5, 60, 0), RAYS));
    }

    #[test]
    fn ore_under_lava_is_unseen_and_the_lava_top_is_seen() {
        let extra = ore_under(BlockKind::Lava);
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        assert!(!ray(&at, eye, (5, 60, 0)));
        assert!(!face_ray(&at, eye, (5, 60, 0), RAYS));
        // The pool's surface: its top face, under open air, is in sight.
        assert!(face_ray(&at, eye, (5, 63, 0), RAYS));
    }

    /// The bot in a tunnel at y 20; a crack two high runs from it to nether bricks six off, with
    /// one column of the crack `medium` (fix-flood-lava).
    fn bricks_behind(medium: BlockKind, rays: bool) -> Option<Source> {
        let mut extra = BTreeMap::new();
        for x in 0..=5 {
            for y in 20..=21 {
                extra.insert((x, y, 0), BlockKind::Air);
            }
        }
        extra.insert((4, 20, 0), medium);
        extra.insert((4, 21, 0), medium);
        extra.insert((6, 20, 0), BlockKind::NetherBricks);
        let at = world(&extra);
        let e = Eye {
            at: &at,
            eye: eye_at((0, 20, 0)),
            goals: [(0, 20, 0), (0, 21, 0)],
            trail: &Trail::default(),
            dimension: "minecraft:the_nether",
            rays,
            flood: true,
        };
        admit(&e, (6, 20, 0))
    }

    #[test]
    fn bricks_behind_lava_with_an_air_crack_stay_unseen() {
        assert_eq!(bricks_behind(BlockKind::Lava, true), None);
        assert_eq!(bricks_behind(BlockKind::Lava, false), None);
    }

    #[test]
    fn bricks_behind_glass_or_water_are_seen() {
        assert_eq!(bricks_behind(BlockKind::Glass, true), Some(Source::Ray));
        assert!(bricks_behind(BlockKind::Water, true).is_some());
        assert_eq!(bricks_behind(BlockKind::Water, false), Some(Source::Flood));
    }

    #[test]
    fn bricks_whose_only_open_face_is_lava_stay_unseen() {
        let mut extra = BTreeMap::new();
        for x in 0..=3 {
            extra.insert((x, 20, 0), BlockKind::Air);
        }
        extra.insert((0, 21, 0), BlockKind::Air);
        extra.insert((4, 20, 0), BlockKind::Lava);
        extra.insert((5, 20, 0), BlockKind::NetherBricks);
        let at = world(&extra);
        let e = Eye {
            at: &at,
            eye: eye_at((0, 20, 0)),
            goals: [(0, 20, 0), (0, 21, 0)],
            trail: &Trail::default(),
            dimension: "minecraft:the_nether",
            rays: false,
            flood: true,
        };
        assert_eq!(admit(&e, (5, 20, 0)), None);
        // The lava itself: its face toward the tunnel is open to the bot's air.
        assert_eq!(admit(&e, (4, 20, 0)), Some(Source::Flood));
    }

    #[test]
    fn an_ore_behind_one_block_of_rock_three_off_is_unseen() {
        let mut extra = BTreeMap::new();
        // The bot in a tunnel at y 20, its cells and the one ahead carved; stone at x 2; iron
        // ore at x 3, three off the eye, with a lone cell of sealed air behind it (the old rule
        // took that air for an exposed face).
        for c in [(0, 20, 0), (0, 21, 0), (1, 20, 0), (1, 21, 0), (4, 20, 0)] {
            extra.insert(c, BlockKind::Air);
        }
        extra.insert((3, 20, 0), BlockKind::IronOre);
        let at = world(&extra);
        let e = Eye {
            at: &at,
            eye: eye_at((0, 20, 0)),
            goals: [(0, 20, 0), (0, 21, 0)],
            trail: &Trail::default(),
            dimension: "minecraft:overworld",
            rays: true,
            flood: true,
        };
        assert_eq!(admit(&e, (3, 20, 0)), None);
        assert_eq!(admit(&e, (4, 20, 0)), None);
        // The rock between: its face toward the bot is seen by a ray.
        assert_eq!(admit(&e, (2, 20, 0)), Some(Source::Ray));
    }

    #[test]
    fn the_trail_remembers_what_the_eye_cannot_see_now() {
        let extra = BTreeMap::new();
        let at = world(&extra);
        let mut trail = Trail::default();
        let ow = "minecraft:overworld";
        // Walked over (20, 64, 0): its floor is on the trail.
        assert_eq!(trail.walk(ow, (20, 64, 0)).len(), 12);
        assert!(trail.walk(ow, (20, 64, 0)).is_empty());
        assert!(trail.walked(ow, (20, 63, 0)));
        assert!(!trail.walked("minecraft:the_end", (20, 63, 0)));
        // From a sealed cell far under it, the floor is seen only by the trail.
        let e = Eye {
            at: &at,
            eye: eye_at((0, 20, 0)),
            goals: [(0, 20, 0), (0, 21, 0)],
            trail: &trail,
            dimension: ow,
            rays: true,
            flood: true,
        };
        assert_eq!(admit(&e, (20, 63, 0)), Some(Source::Walked));
        assert_eq!(admit(&e, (21, 63, 5)), None);
    }

    #[test]
    fn the_trail_keeps_the_first_cells_of_a_column() {
        let mut trail = Trail::default();
        let ow = "minecraft:overworld";
        let mut kept = 0;
        for y in 0..(TRAIL_PER_COLUMN as i32 + 10) {
            kept += usize::from(trail.ray_hit(ow, (0, y, 0)));
        }
        assert_eq!(kept, TRAIL_PER_COLUMN);
        assert!(trail.rayed(ow, (0, 0, 0)));
        assert!(!trail.rayed(ow, (0, TRAIL_PER_COLUMN as i32 + 5, 0)));
    }

    #[test]
    fn a_look_round_stops_each_ray_at_its_first_block() {
        let extra = BTreeMap::new();
        let at = world(&extra);
        let eye = eye_at((0, 64, 0));
        let (passed, hit) = cast(&at, eye, [0.0, -1.0, 0.0]);
        assert_eq!(passed, vec![(0, 64, 0)]);
        assert_eq!(hit, Some((0, 63, 0)));
        // Straight up: out of the loaded world, no hit.
        let (_, hit) = cast(&at, eye, [0.0, 1.0, 0.0]);
        assert_eq!(hit, None);
        let dirs = fan(64, 0);
        assert_eq!(dirs.len(), 64);
        assert!(
            dirs.iter()
                .all(|d| ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) - 1.0).abs() < 1e-9)
        );
        assert_ne!(fan(64, 1), dirs);
    }

    #[test]
    fn the_admitted_counts_add_by_source() {
        let mut a = Admitted::default();
        a.add(Source::Flood);
        a.add(Source::Ray);
        a.add(Source::Ray);
        a.add(Source::Walked);
        assert_eq!(
            a,
            Admitted {
                flood: 1,
                ray: 2,
                walked: 1
            }
        );
        let base = Admitted {
            flood: 1,
            ray: 0,
            walked: 0,
        };
        assert_eq!(
            a.since(&base),
            Admitted {
                flood: 0,
                ray: 2,
                walked: 1
            }
        );
    }
}
