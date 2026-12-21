//! The travel tunnel (docs/problems/nether-tunnel.md): the way to a place no walk reaches, cut
//! through rock. A route of feet cells is searched from the feet to within reach of the target,
//! each move a level step, a stair up or a stair down (the same three cuts `stairs` makes), and
//! the staircase task cuts it a few steps at a time (`Stairs::along`).
//!
//! What the search may know (strict no X-ray): a cell that is open, and a block with an open cell
//! beside it (an exposed face), are read as they are; lava and water are read where the top of
//! their column is exposed (a lake under its own surface). Everything else is rock: unknown,
//! taken as diggable and as a floor. What rock hides (a lava pocket, magma, gravel) is met by the
//! staircase's own refusal one step ahead, as before; the planner then blocks that cell and the
//! route is searched again round it.
//!
//! The route keeps out of trouble by cost, not by rule: a step under `SAFE_Y` (the Nether's lava
//! sea and the magma round it) costs more, so a long route climbs first and comes down at the far
//! end; a step in the open (a cavern, a ledge over lava) costs more than one cut through rock.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use data::BlockKind;
use world::{BlockPos, World};

use crate::path::{self, Cell, Class};
use crate::stairs::{self, Stairs};
use crate::{Plan, Task};

/// Feet under this height pay `LOW_COST` a step. The Nether's lava sea fills to y 31 and magma
/// lies in the netherrack to about y 37 round it (race 45194253932 lane 5's world: the survey in
/// docs/problems/nether-tunnel.md); 40 leaves a floor at 39, two blocks over the highest magma
/// seen there.
pub const SAFE_Y: i32 = 40;
/// The lowest feet height a Nether tunnel enters from above: the lava sea fills to y 31, so feet at
/// 33 stand over the floor block at 32. A stair down past it comes out in a lava lake the bot has
/// not seen (no X-ray: #312's lane 1 of race 48608062956 cut stairs down from y 41 to the door at
/// (-279, 31, 41) and burned from 20 to 1.5; the `SAFE_Y` cost is a price, not a wall).
pub const LAVA_FLOOR_Y: i32 = 33;
/// The extra cost of a step under `SAFE_Y`: four stairs up (4 each) are repaid within three
/// steps, so any route longer than that climbs first.
pub const LOW_COST: u32 = 6;
/// The extra cost of a step in the open (more than a tunnel's own two open sides round the feet
/// and head): a cut through rock (3) is cheaper than a walk across a cavern floor (1 + 4), a
/// short crossing still cheaper than a long way round.
pub const OPEN_COST: u32 = 4;
/// Nodes a search may expand: the 110-block route of the survey world took about 6,000.
pub const MAX_NODES: u32 = 60_000;
/// The search box: this far beyond the feet and the target on the plane, and this far over the
/// higher of them (and `SAFE_Y`).
pub const MARGIN: i32 = 40;
pub const RISE: i32 = 16;
/// The box is never wider than this on a side (the grids are two bytes a cell).
pub const MAX_SPAN: i32 = 288;
/// Within this of the target's centre the route is done: under `world::stage::FORTRESS_NEAR` (6),
/// so the stage is met a step before the route ends.
pub const REACH: f64 = 5.0;
/// A partial route (the target not reached within the nodes, or beyond the loaded chunks) is
/// taken when it ends this much nearer on the plane than it starts.
pub const PARTIAL_GAIN: i32 = 8;
/// Segments begun without the feet coming nearer the target (on the plane) before the tunnel is
/// given up and its target refused: 16 segments are up to 96 cells, and the way round the cavern
/// of the survey world runs 25 cells with no gain.
pub const MAX_STALLS: u32 = 16;
/// Steps that ended short at one cell, with nothing the staircase refuses there, before the cell
/// is blocked: one short segment may be a task cut by a meal or a fight.
pub const SHORT_STRIKES: u32 = 2;

/// The target's own structure: bricks this near it on the plane (and twice that in height) end a
/// route as it does, at most `GOALS` of them, the nearest the feet first. The stage is "within 6
/// of any brick seen", and the brick first seen is often the foot of a pillar in the lava.
pub const GOAL_SPREAD: i32 = 12;
pub const GOALS: usize = 48;

/// Steps a stretch cuts before the planner looks again: `stairs::STAIR_DEPTH`.
pub const STRETCH: usize = 6;

const UNREAD: u8 = 0;
const UNLOADED: u8 = 1;
const OPEN: u8 = 2;
const LAVA: u8 = 3;
const WATER: u8 = 4;
/// A full block a walk stands on, or anything unseen.
const ROCK: u8 = 5;
/// Seen, dug like rock, never stood on: magma, soul sand, anything the route calls awkward.
const HOT: u8 = 6;
/// Seen gravel or sand: a floor, never left over an opened cell.
const FALLS: u8 = 7;
/// Seen, neither open nor a floor (a plant, a fire).
const ODD: u8 = 8;
/// Never opened: a portal's own blocks (a step in is a trip home) and its frame, bedrock.
const WALL: u8 = 9;

const SIDES: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];
const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// A fortress's blocks: a wall to a tunnel on the way home (`Limits::bricks_wall`).
pub const FORTRESS_BLOCKS: &[BlockKind] = &[
    BlockKind::NetherBricks,
    BlockKind::NetherBrickFence,
    BlockKind::NetherBrickStairs,
    BlockKind::NetherBrickSlab,
    BlockKind::NetherBrickWall,
    BlockKind::CrackedNetherBricks,
    BlockKind::ChiseledNetherBricks,
];

/// The world as the tunnel may know it, read once a cell inside a box.
struct Sight<'a> {
    w: &'a World,
    lo: Cell,
    dims: (i32, i32, i32),
    raw: Vec<u8>,
    seen: Vec<u8>,
    /// Nether bricks read as a wall (`Limits::bricks_wall`).
    bricks_wall: bool,
}

impl<'a> Sight<'a> {
    fn new(w: &'a World, lo: Cell, hi: Cell) -> Self {
        let dims = (
            (hi.0 - lo.0 + 1).max(1),
            (hi.1 - lo.1 + 1).max(1),
            (hi.2 - lo.2 + 1).max(1),
        );
        let n =
            usize::try_from(i64::from(dims.0) * i64::from(dims.1) * i64::from(dims.2)).unwrap_or(0);
        Self {
            w,
            lo,
            dims,
            raw: vec![UNREAD; n],
            seen: vec![UNREAD; n],
            bricks_wall: false,
        }
    }

    fn index(&self, (x, y, z): Cell) -> Option<usize> {
        let (dx, dy, dz) = (x - self.lo.0, y - self.lo.1, z - self.lo.2);
        if dx < 0 || dy < 0 || dz < 0 || dx >= self.dims.0 || dy >= self.dims.1 || dz >= self.dims.2
        {
            return None;
        }
        usize::try_from((dy * self.dims.2 + dz) * self.dims.0 + dx).ok()
    }

    /// The block as it is, whether or not it has been seen.
    fn raw(&mut self, c: Cell) -> u8 {
        let Some(i) = self.index(c) else {
            return UNLOADED;
        };
        if let Some(v) = self.raw.get(i).copied()
            && v != UNREAD
        {
            return v;
        }
        let state = self.w.state_at(BlockPos::new(c.0, c.1, c.2));
        let v = match state.and_then(data::block_of_state) {
            None => UNLOADED,
            Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir) => OPEN,
            Some(BlockKind::Lava) => LAVA,
            Some(
                BlockKind::NetherPortal
                | BlockKind::EndPortal
                | BlockKind::Obsidian
                | BlockKind::CryingObsidian
                | BlockKind::Bedrock,
            ) => WALL,
            // Issue 19f: an infested block is never opened (a silverfish wakes).
            Some(k) if stairs::infested(Some(k)) => WALL,
            Some(k) if self.bricks_wall && FORTRESS_BLOCKS.contains(&k) => WALL,
            Some(k) => match path::classify(state) {
                Class::Water => WATER,
                Class::Lava => LAVA,
                Class::Solid if stairs::falls(Some(k)) => FALLS,
                Class::Solid => ROCK,
                Class::Awkward => HOT,
                Class::Clear => ODD,
                Class::Unknown => UNLOADED,
            },
        };
        if let Some(slot) = self.raw.get_mut(i) {
            *slot = v;
        }
        v
    }

    fn exposed(&mut self, (x, y, z): Cell) -> bool {
        SIDES
            .iter()
            .any(|(dx, dy, dz)| self.raw((x + dx, y + dy, z + dz)) == OPEN)
    }

    /// The block as the tunnel may know it: see the module's note.
    fn at(&mut self, c: Cell) -> u8 {
        let Some(i) = self.index(c) else {
            return UNLOADED;
        };
        if let Some(v) = self.seen.get(i).copied()
            && v != UNREAD
        {
            return v;
        }
        let r = self.raw(c);
        let v = match r {
            HOT | FALLS => {
                if self.exposed(c) {
                    r
                } else {
                    ROCK
                }
            }
            LAVA | WATER => {
                // The top of this fluid's column, 24 cells up at most.
                let mut top = c;
                for _ in 0..24 {
                    let over = (top.0, top.1 + 1, top.2);
                    if self.raw(over) != r {
                        break;
                    }
                    top = over;
                }
                if self.exposed(top) { r } else { ROCK }
            }
            other => other,
        };
        if let Some(slot) = self.seen.get_mut(i) {
            *slot = v;
        }
        v
    }

    /// May a step open `cells` onto `floor`, by what is known. `laid`: the floor is open and a
    /// held block is laid there first (a stair up from a cavern's floor), with nothing but open
    /// air or rock under it and no lava beside either.
    fn takes(&mut self, cells: &[Cell], floor: Cell, laid: bool) -> bool {
        if laid {
            let under = (floor.0, floor.1 - 1, floor.2);
            if self.at(floor) != OPEN || !matches!(self.at(under), OPEN | ROCK | FALLS) {
                return false;
            }
            // Ground near under it: laid over a cavern's floor, never out over a drop.
            let mut ground = false;
            for d in 1..=stairs::LAY_OVER {
                match self.at((floor.0, floor.1 - d, floor.2)) {
                    OPEN => {}
                    ROCK | FALLS => {
                        ground = true;
                        break;
                    }
                    _ => break,
                }
            }
            if !ground {
                return false;
            }
            for c in [floor, under] {
                for (dx, dy, dz) in SIDES {
                    if matches!(self.at((c.0 + dx, c.1 + dy, c.2 + dz)), LAVA | WATER) {
                        return false;
                    }
                }
            }
        } else if !matches!(self.at(floor), ROCK | FALLS) {
            return false;
        }
        for c in cells {
            if !matches!(self.at(*c), OPEN | ROCK | HOT | FALLS | ODD) {
                return false;
            }
            for (dx, dy, dz) in SIDES {
                if self.at((c.0 + dx, c.1 + dy, c.2 + dz)) == LAVA {
                    return false;
                }
            }
        }
        cells
            .iter()
            .max_by_key(|c| c.1)
            .is_none_or(|top| self.at((top.0, top.1 + 1, top.2)) != FALLS)
    }

    /// Open cells beside the feet and the head, of the eight.
    fn open_sides(&mut self, (x, y, z): Cell) -> usize {
        DIRS.iter()
            .flat_map(|(dx, dz)| [(x + dx, y, z + dz), (x + dx, y + 1, z + dz)])
            .filter(|c| self.at(*c) == OPEN)
            .count()
    }
}

/// The cells a step from `from` to the next feet cell `to` opens (top first) and the floor it
/// lands on: a level step, a stair up or a stair down, as `stairs` cuts them. `None` when `to` is
/// not one step away.
pub fn opened(from: Cell, to: Cell) -> Option<(Vec<Cell>, Cell)> {
    let (dx, dy, dz) = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
    if dx.abs() + dz.abs() != 1 {
        return None;
    }
    let floor = (to.0, to.1 - 1, to.2);
    match dy {
        0 => Some((vec![(to.0, to.1 + 1, to.2), to], floor)),
        1 => Some((stairs::up_step(from, (dx, dz)).1, floor)),
        -1 => Some((
            vec![(to.0, from.1 + 1, to.2), (to.0, from.1, to.2), to],
            floor,
        )),
        _ => None,
    }
}

/// The staircase's refusal of the step from `from` to `to`, as the planner asks it afterwards:
/// a stair up whose floor is open is laid, not refused, while a block to lay is held.
pub fn step_refusal(w: &World, from: Cell, to: Cell) -> Option<String> {
    let (cells, floor) = opened(from, to)?;
    if !stairs::lays(w, from, to).is_empty() && stairs::lay_item(w).is_some() {
        return None;
    }
    stairs::refusal(w, &cells, floor)
}

fn within_reach((x, y, z): Cell, target: Cell) -> bool {
    let d = [
        f64::from(target.0 - x),
        f64::from(target.1) + 0.5 - f64::from(y),
        f64::from(target.2 - z),
    ];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= REACH
}

fn flat(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs() + (a.2 - b.2).abs()
}

/// A tunnel route: the feet cells from the start (first) on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub cells: Vec<Cell>,
    /// Whether it ends within reach of the target; else it is the nearest the search came.
    pub found: bool,
    pub expanded: u32,
    /// Stairs down the search did not take inside a fortress's footprint (`route_keeping`).
    pub down_refused: u32,
    /// Steps down into the lava sea's depth (`LAVA_FLOOR_Y`) the search did not take.
    pub lava_refused: u32,
}

/// Rock within this many steps of a cell found bad is suspect, and a step into it costs
/// `SUSPECT_COST` more: what refused one step (a soul sand face, a lava pocket) is seldom one
/// block. Race 45337739022: 19 refusals one after another along one soul sand face, each route
/// stepping to the cell beside the last one blocked, about 2,500 ticks a bot.
pub const SUSPECT_NEAR: i32 = 3;
pub const SUSPECT_COST: u32 = 8;

/// The cost of each block a laid stair places (`LAY_COST`): a stair up through rock stays
/// cheaper than one built in the open.
pub const LAY_COST: u32 = 2;

/// The cheapest tunnel found from `from` to within `REACH` of any of `goals` (the first is the
/// target the search runs at; the rest are the same structure's cells near it), never stepping
/// onto a `blocked` cell: a weighted A* over level steps and stairs, with stairs up laid from
/// held blocks where there is nothing to step onto when `lay`. `None` when there is no way that
/// ends `PARTIAL_GAIN` nearer. Pure and deterministic.
pub fn route(
    w: &World,
    from: Cell,
    goals: &[Cell],
    blocked: &BTreeSet<Cell>,
    lay: bool,
    max_nodes: u32,
) -> Option<Route> {
    route_keeping(w, from, goals, blocked, lay, max_nodes, Limits::default())
}

/// What a heading's tunnel asks of its route beyond a fortress's (issue 17d,
/// docs/problems/heading.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    /// No stair down into this (a fortress's brick bounds, padded: issue 17c, clojurecraft #715:
    /// a fortress's floors are thin over the lava sea, and a stair cut down through one comes out
    /// over it).
    pub footprint: Option<(i32, i32, i32, i32)>,
    /// Open cells cost no more than a step (no `OPEN_COST`): pickaxe uses are a heading's scarce
    /// resource, so its tunnel walks what is open and cuts only what is not. A fortress's tunnel
    /// keeps to rock, out of the open where ghasts and piglins are.
    pub open_cheap: bool,
    // >>> overland and stronghold (Q4): the highest feet y (a portal room's floor + 6). `SAFE_Y`'s
    // cost under y 40 is the Nether's lava sea; in the overworld it took two routes to a room at
    // y 17 up to y 40 under a river and into its water (races 45703184922, 45706776687).
    pub max_y: Option<i32>,
    // <<< overland and stronghold
    // >>> Q6 (issue 19): a step with open air in the two cells over the head pays `COVER_COST`:
    // the way home's last leg keeps 2 of rock over it from the soul sand valley's skeletons
    // (race 45727347488 lane 0: 8 arrows on the walk, the last off a ledge).
    pub cover: bool,
    // <<< Q6
    // >>> Q8 (issue 19): nether bricks are a wall: the way home never opens a fortress (race
    // 45753006452 lane 1 tunnelled level through its bricks at (72, 61, 150) into a corridor and
    // took two wither skeleton blows and the wither, 19.8 to 5.6, with nothing to heal).
    pub bricks_wall: bool,
    // <<< Q8
    // >>> Q8 (issue 19): the route ends with the feet in a goal cell, not within reach of it (Q10's
    // race 45774326055: six lanes 4 over the front's tunnel cell, "0 steps (ends within reach)",
    // 10,000 ticks idle at the door).
    pub feet_in: bool,
    // <<< Q8
}

// >>> Q6 (issue 19): a step under open air costs as much as a step by a cell found bad
// (`SUSPECT_COST`): a stair down through rock (about 3 digs) is cheaper than two steps in the
// open, so a route from the open goes under first and stays under.
pub const COVER_COST: u32 = 8;
/// A covered route pays `HIGH_COST` a step more than `DEEP_SLACK` over the higher of its target
/// and `SAFE_Y`: a stair down (3 digs) then costs no more than a level step up high (2 digs and
/// this), so the route goes deep first and crosses under the valley in thick rock (race
/// 45742933645 lane 0 tunnelled level at y 74 to 77 under the soul sand valley's floor and took 7
/// skeleton arrows through its open sides).
pub const HIGH_COST: u32 = 2;
pub const DEEP_SLACK: i32 = 4;
// <<< Q6

/// `route` within `limits`.
pub fn route_keeping(
    w: &World,
    from: Cell,
    goals: &[Cell],
    blocked: &BTreeSet<Cell>,
    lay: bool,
    max_nodes: u32,
    limits: Limits,
) -> Option<Route> {
    let footprint = limits.footprint;
    let mut down_refused = 0;
    let mut lava_refused = 0;
    let nether = w
        .dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:the_nether");
    let target = *goals.first()?;
    // The box: the feet and the target with a margin, the target pulled in when it is far.
    let pull = |f: i32, t: i32| f + (t - f).clamp(-(MAX_SPAN - 2 * MARGIN), MAX_SPAN - 2 * MARGIN);
    let near = (pull(from.0, target.0), target.1, pull(from.2, target.2));
    let lo = (
        from.0.min(near.0) - MARGIN,
        from.1.min(near.1) - 8,
        from.2.min(near.2) - MARGIN,
    );
    let hi = (
        from.0.max(near.0) + MARGIN,
        from.1.max(near.1).max(SAFE_Y) + RISE,
        from.2.max(near.2) + MARGIN,
    );
    // >>> overland and stronghold (Q4): the cap, never under the feet or the target.
    let hi = match limits.max_y {
        // `max_y` is the highest feet y: the box holds the head one over it.
        Some(top) => (hi.0, hi.1.min(top.max(from.1).max(target.1) + 1), hi.2),
        None => hi,
    };
    // <<< overland and stronghold
    let mut sight = Sight::new(w, lo, hi);
    sight.bricks_wall = limits.bricks_wall;
    let mut suspect: BTreeSet<Cell> = BTreeSet::new();
    for b in blocked {
        for dx in -SUSPECT_NEAR..=SUSPECT_NEAR {
            for dy in -SUSPECT_NEAR..=SUSPECT_NEAR {
                for dz in -SUSPECT_NEAR..=SUSPECT_NEAR {
                    if dx.abs() + dy.abs() + dz.abs() <= SUSPECT_NEAR {
                        suspect.insert((b.0 + dx, b.1 + dy, b.2 + dz));
                    }
                }
            }
        }
    }
    // Twice the cheapest step a block: the search runs at the target and takes the first way.
    let h = |c: Cell| -> u32 {
        let d = flat(c, target).unsigned_abs() * 6;
        d + (c.1 - target.1).unsigned_abs()
    };
    // Each node: its cost and the node it was reached from.
    let mut best: BTreeMap<Cell, (u32, Cell)> = BTreeMap::new();
    let mut closed: BTreeSet<Cell> = BTreeSet::new();
    let mut heap: BinaryHeap<Reverse<(u32, u32, Cell)>> = BinaryHeap::new();
    best.insert(from, (0, from));
    heap.push(Reverse((h(from), 0, from)));
    let mut nearest = (flat(from, target), 0u32, from);
    let mut expanded = 0;
    let mut end = None;
    while let Some(Reverse((_, g, c))) = heap.pop() {
        if !closed.insert(c) {
            continue;
        }
        let reached = if limits.feet_in {
            goals.contains(&c)
        } else {
            goals.iter().any(|g| within_reach(c, *g))
        };
        if reached {
            end = Some(c);
            break;
        }
        let d = flat(c, target);
        if d < nearest.0 || (d == nearest.0 && g < nearest.1) {
            nearest = (d, g, c);
        }
        expanded += 1;
        if expanded >= max_nodes {
            break;
        }
        for (dx, dz) in DIRS {
            for dy in [0, 1, -1] {
                let to = (c.0 + dx, c.1 + dy, c.2 + dz);
                if closed.contains(&to) || blocked.contains(&to) {
                    continue;
                }
                if dy == -1 && footprint.is_some_and(|b| crate::endermen::in_footprint(b, to)) {
                    down_refused += 1;
                    continue;
                }
                if nether && to.1 < LAVA_FLOOR_Y && c.1 >= LAVA_FLOOR_Y {
                    lava_refused += 1;
                    continue;
                }
                let Some((cells, floor)) = opened(c, to) else {
                    continue;
                };
                let laid = !sight.takes(&cells, floor, false);
                if laid && !(lay && dy == 1 && sight.takes(&cells, floor, true)) {
                    continue;
                }
                let digs = cells.iter().filter(|x| sight.at(**x) != OPEN).count();
                let mut cost = 1 + u32::try_from(digs).unwrap_or(3);
                if to.1 < SAFE_Y {
                    cost += LOW_COST;
                }
                if laid {
                    cost += 2 * LAY_COST;
                }
                if digs > 0 && suspect.contains(&to) {
                    cost += SUSPECT_COST;
                }
                if !limits.open_cheap && sight.open_sides(to) > 4 {
                    cost += OPEN_COST;
                }
                // >>> Q6
                if limits.cover
                    && (sight.at((to.0, to.1 + 2, to.2)) == OPEN
                        || sight.at((to.0, to.1 + 3, to.2)) == OPEN)
                {
                    cost += COVER_COST;
                }
                if limits.cover && to.1 > target.1.max(SAFE_Y) + DEEP_SLACK {
                    cost += HIGH_COST;
                }
                // <<< Q6
                let g2 = g + cost;
                if best.get(&to).is_none_or(|(old, _)| g2 < *old) {
                    best.insert(to, (g2, c));
                    heap.push(Reverse((g2 + h(to), g2, to)));
                }
            }
        }
    }
    let found = end.is_some();
    let last = match end {
        Some(c) => c,
        None if nearest.0 + PARTIAL_GAIN <= flat(from, target) => nearest.2,
        None => return None,
    };
    let mut cells = vec![last];
    let mut at = last;
    while at != from {
        at = best.get(&at)?.1;
        cells.push(at);
    }
    cells.reverse();
    Some(Route {
        cells,
        found,
        expanded,
        down_refused,
        lava_refused,
    })
}

/// Whether a tunnel target set in the dimension `set_in` is still a target in the dimension
/// `now`: a cell is a place in one dimension, so only there. A target with no dimension kept
/// (set before it was recorded) is held as before, and so is every target with the switch `on`
/// false (config/route.toml `travel_target_by_dimension`).
pub fn target_held(set_in: Option<&str>, now: Option<&str>, on: bool) -> bool {
    !on || set_in.is_none() || set_in == now
}

/// The planner's memory of its tunnel: the target held, the route, the cells found bad. Every
/// field defaults: a moment written before a field was added still loads.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Travel {
    pub target: Option<Cell>,
    /// The dimension `target` was set in, by name (`target_held`); none on a target set before
    /// this was kept.
    pub dimension: Option<String>,
    pub route: Vec<Cell>,
    pub blocked: BTreeSet<Cell>,
    /// The nearest the feet have come to the target on the plane, and the segments begun since.
    pub best: i32,
    pub stalls: u32,
    /// Where the last segment began (its index on the route).
    pub began: Option<usize>,
    /// The cell a segment last ended short of with nothing refused there, and how often.
    pub short: Option<(Cell, u32)>,
    /// With no bricks seen: the compass heading held, and whether the target is a leg along it
    /// (not a brick).
    #[serde(default)]
    pub heading: Option<(i32, i32)>,
    #[serde(default)]
    pub exploring: bool,
    /// Counted for the ledger: routes searched, segments begun, cells blocked.
    pub routes: u32,
    pub segments: u32,
    pub refused: u32,
    /// A heading's cut cells behind the feet (docs/problems/heading.md): blocked for the route
    /// as `blocked` is, set by `heading_tunnel` and cleared by every other tunnel.
    #[serde(default)]
    pub paced: BTreeSet<Cell>,
    /// A heading tunnel's fortress footprint (`endermen::fortress_bounds`): no stair down in it.
    #[serde(default)]
    pub footprint: Option<(i32, i32, i32, i32)>,
    /// A heading tunnel's: open cells cost a step (`Limits::open_cheap`).
    #[serde(default)]
    pub open_cheap: bool,
    // >>> overland and stronghold (Q4): `Limits::max_y`, set by `tunnel_toward_capped` only.
    #[serde(default)]
    pub max_y: Option<i32>,
    // <<< overland and stronghold
    // >>> Q6 (issue 19): the target whose routes keep cover (`Limits::cover`), set by
    // `tunnel_toward_covered` only; any other target's route has none.
    #[serde(default)]
    pub cover: Option<Cell>,
    // >>> Q8 (issue 19): the target whose route ends with the feet in it (`Limits::feet_in`), set by
    // the way home's last leg for the front's tunnel cell only.
    #[serde(default)]
    pub feet_in: Option<Cell>,
    // <<< Q8
    // <<< Q6
    // >>> G4 (docs/problems/fortress-search.md): the search leg's walks begun
    // (`Plan::search_walk`), reset with each new leg.
    #[serde(default)]
    pub walk_tries: u32,
    /// The search leg's target, walked or tunnelled.
    #[serde(default)]
    pub search_leg: Option<Cell>,
    // <<< G4
    // >>> gen-g4: fortress breaches begun (`Plan::fortress_breach`).
    #[serde(default)]
    pub breaches: u32,
    /// Wall 20: far walks bridged to a fortress pillar's face, and stairs cut up into it.
    #[serde(default)]
    pub face_walks: u32,
    #[serde(default)]
    pub face_climbs: u32,
    /// The explore legs' progress invariant (`explore_stuck`).
    #[serde(default)]
    pub stuck: crate::explore_stuck::Stuck,
    /// Bricks the spawner search's corridor walk tried, and the tick each may be tried again:
    /// its own list, so the dig toward a brick and the breach are not refused by a walk's miss.
    #[serde(default)]
    pub corridor_tried: Vec<(Cell, u64)>,
    /// The spawner search's corridor walks and digs begun (fortress-search.md wall 23).
    #[serde(default)]
    pub corridor_walks: u32,
    /// Past `CORRIDOR_FLOOR_WALKS` of them: the fortress's floors first from now on.
    #[serde(default)]
    pub floors_first: bool,
    /// Nether shields given up for a full pack (fortress-search.md wall 21).
    #[serde(default)]
    pub shield_full: u32,
    /// `explore_walk`'s legs begun along a quarter (`Plan::explore_ahead`) and its `Afar`
    /// fallbacks (fortress-search.md wall 9).
    #[serde(default)]
    pub ahead_legs: u32,
    #[serde(default)]
    pub any_legs: u32,
    /// Raw meat cooked at a furnace right after another smelt (`Plan::after_smelt`,
    /// fortress-search.md wall 10).
    #[serde(default)]
    pub side_cooks: u32,
    /// A cook on the way waits for the next choice (`Plan::choose`) with no window open.
    #[serde(default)]
    pub cook_due: bool,
    /// Walks away to climb to the surface from elsewhere (`SURFACE_MOVES`, wall 11).
    #[serde(default)]
    pub surface_moves: u32,
    /// Furnaces refused after a batch failed `Slow` there (`Plan::after_smelt`, wall 13).
    #[serde(default)]
    pub slow_furnaces: u32,
    /// Digs to the spawner's deck with no walk to its fight post (`Plan::spawner_task`, wall 15).
    #[serde(default)]
    pub deck_digs: u32,
    /// blaze-cue: blazes seen together walked or dug to with no spawner seen (wall 39).
    #[serde(default)]
    pub blaze_cues: u32,
    /// Holds of a shooter kind out of reach after a "no way to" give-up (wall 16).
    #[serde(default)]
    pub no_way_holds: u32,
    // <<< gen-g4
}

/// What a stretch of route does, for the note: "stairs up", "level" or "stairs down".
fn phase(cells: &[Cell]) -> &'static str {
    let (Some(a), Some(b)) = (cells.first(), cells.last()) else {
        return "level";
    };
    match b.1 - a.1 {
        d if d > 0 => "stairs up",
        d if d < 0 => "stairs down",
        _ => "level",
    }
}

/// Blocks a leg of the search tunnel runs along its heading before the next is set: three
/// chunks, so each leg loads a new row of columns ahead (bricks with an open face in a loaded
/// column are seen through rock).
pub const EXPLORE_LEG: i32 = 48;

impl Plan {
    /// With no bricks seen and no walk out: a tunnel on a held compass heading, a leg at a time,
    /// at the travel height. A leg with no way turns the heading a quarter, once a call.
    pub fn explore_tunnel(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        // >>> G4: wood for the tool reserve's pickaxes first, while a stem is near.
        if let Some(t) = self.search_wood(w, tick) {
            return Some(t);
        }
        // fx-ready (#218): the last pickaxe is kept for the way home; the search walks.
        if self.last_pickaxe_kept(w, tick) {
            return None;
        }
        // A walk ends at the ground's height, so a leg is done on the plane too.
        let search = crate::fortress_search::rules(self);
        // <<< G4
        // >>> G4: the leg is its own field: a walked leg never sets the tunnel's target.
        let leg = self
            .travel
            .search_leg
            // <<< G4
            .filter(|t| self.travel.exploring && !self.refused_now(*t, tick))
            .filter(|t| !within_reach(feet, *t))
            // >>> G4
            .filter(|t| !crate::fortress_search::leg_reached(feet, *t, search.reach));
        // <<< G4
        let target = match leg {
            Some(t) => t,
            None => {
                let (s, c) = self.heading.to_radians().sin_cos();
                let from_explore = if s.abs() >= c.abs() {
                    (if s > 0.0 { -1 } else { 1 }, 0)
                } else {
                    (0, if c > 0.0 { 1 } else { -1 })
                };
                let (dx, dz) = *self.travel.heading.get_or_insert(from_explore);
                // >>> G4: the leg's height held in the fortress band (a tunnel sees only its
                // own walls; race 46818615337's tunnels at y 69 to 74 passed over bricks at 58).
                let y = crate::fortress_search::band_y(feet.1, search.band).max(SAFE_Y);
                self.travel.walk_tries = 0;
                // <<< G4
                let t = (feet.0 + dx * EXPLORE_LEG, y, feet.2 + dz * EXPLORE_LEG);
                // >>> G4
                self.travel.search_leg = Some(t);
                // <<< G4
                self.note(
                    tick,
                    format!("search tunnel leg toward {t:?}"),
                    format!(
                        "{why}; the heading ({dx}, {dz}) is held; y {y} in the band {} to {}",
                        search.band.0, search.band.1
                    ),
                );
                t
            }
        };
        self.travel.exploring = true;
        // >>> G4: open ground first, where sight lines are long; the tunnel when it has no way.
        if let Some(t) = self.search_walk(w, target, why, tick) {
            return Some(t);
        }
        // <<< G4
        // >>> G4: the route's box topped at the band (never under the feet): race 46923331619's
        // routes to a leg at y 62 climbed to 70 to 75 and ended at 67, within reach of the
        // target, and passed over the bricks at (-34, 58, -369) again.
        let task = self.travel_tunnel_capped(w, target, search.band.1, ("the heading", why), tick);
        // <<< G4
        if task.is_none() {
            let (dx, dz) = self.travel.heading.unwrap_or((1, 0));
            self.travel.heading = Some((-dz, dx));
            self.note(
                tick,
                format!("search tunnel turned to ({}, {})", -dz, dx),
                format!("no way on ({dx}, {dz})"),
            );
        }
        task
    }

    /// The next stretch of the travel tunnel toward `target`, or `None` when there is no way (the
    /// target is then refused a while). Called each time the planner looks again: what the last
    /// stretch did is read from where the feet are on the route, a step that failed is blocked
    /// and the route searched again, and a tunnel that stops coming nearer is given up.
    pub(crate) fn travel_tunnel(
        &mut self,
        w: &World,
        target: Cell,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.paced.clear();
        self.travel.footprint = None;
        self.travel.open_cheap = false;
        self.travel.max_y = None;
        self.tunnel(w, target, true, (what, why), tick)
    }

    // >>> G4
    /// `travel_tunnel` with the route's box topped at `max_y` feet (the fortress search's band).
    pub(crate) fn travel_tunnel_capped(
        &mut self,
        w: &World,
        target: Cell,
        max_y: i32,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.paced.clear();
        self.travel.footprint = None;
        self.travel.open_cheap = false;
        self.travel.max_y = Some(max_y);
        self.tunnel(w, target, true, (what, why), tick)
    }
    // <<< G4

    /// A heading's leg by tunnel (docs/problems/heading.md): as `tunnel_toward`, its route never
    /// stepping into `paced` (the heading's cut cells behind the feet).
    pub fn heading_tunnel(
        &mut self,
        w: &World,
        target: Cell,
        paced: BTreeSet<Cell>,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.exploring = false;
        self.travel.paced = paced;
        self.travel.footprint = crate::endermen::fortress_bounds(w);
        self.travel.open_cheap = true;
        self.travel.max_y = None;
        self.tunnel(w, target, false, (what, why), tick)
    }

    // >>> overland and stronghold (Q4)
    /// `tunnel_toward` with the route's box topped at `max_y` (a portal room's floor + 6).
    pub fn tunnel_toward_capped(
        &mut self,
        w: &World,
        target: Cell,
        max_y: i32,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.exploring = false;
        self.travel.paced.clear();
        self.travel.footprint = None;
        self.travel.open_cheap = false;
        self.travel.max_y = Some(max_y);
        self.tunnel(w, target, false, (what, why), tick)
    }
    // <<< overland and stronghold

    // >>> Q6 (issue 19)
    /// `tunnel_toward` keeping 2 of rock over the head where it can (`Limits::cover`).
    pub fn tunnel_toward_covered(
        &mut self,
        w: &World,
        target: Cell,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.exploring = false;
        self.travel.paced.clear();
        self.travel.footprint = None;
        self.travel.open_cheap = false;
        self.travel.max_y = None;
        self.travel.cover = Some(target);
        self.tunnel(w, target, false, (what, why), tick)
    }
    // <<< Q6

    /// The travel tunnel to one cell (a spawner, a place): as `travel_tunnel`, but the route ends
    /// only within `REACH` of `target` itself, never at a brick near it. For any task that has a
    /// target seen and no walk to it; call it each time the planner looks again.
    pub fn tunnel_toward(
        &mut self,
        w: &World,
        target: Cell,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        self.travel.exploring = false;
        self.travel.paced.clear();
        self.travel.footprint = None;
        self.travel.open_cheap = false;
        self.travel.max_y = None;
        self.tunnel(w, target, false, (what, why), tick)
    }

    fn tunnel(
        &mut self,
        w: &World,
        target: Cell,
        bricks: bool,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        if self.travel.target != Some(target) {
            // A new target, or the same fortress's nearer brick: the cells found bad stay bad.
            let keep = self.travel.target.is_some_and(|t| flat(t, target) <= 32);
            if !keep {
                self.travel.blocked.clear();
            }
            self.travel.target = Some(target);
            self.travel.dimension = w.dimension.as_ref().map(|d| d.name.clone());
            self.travel.best = flat(feet, target) + 1;
            self.travel.stalls = 0;
            self.travel.short = None;
            self.travel.route.clear();
            self.travel.began = None;
        }
        // What the last stretch did.
        if let Some(began) = self.travel.began.take() {
            match self.travel.route.iter().position(|c| *c == feet) {
                None => {
                    self.note(
                        tick,
                        format!("tunnel off its route at {feet:?}"),
                        "the route is searched again from here".to_owned(),
                    );
                    self.travel.route.clear();
                }
                Some(i) => {
                    let cut = i.saturating_sub(began);
                    let next = self.travel.route.get(i + 1).copied();
                    if let Some(next) = next
                        && cut < STRETCH
                    {
                        let refused = step_refusal(w, feet, next);
                        let strikes = match self.travel.short {
                            Some((c, n)) if c == next => n + 1,
                            Some(_) | None => 1,
                        };
                        self.travel.short = Some((next, strikes));
                        if refused.is_some() || strikes >= SHORT_STRIKES {
                            self.travel.blocked.insert(next);
                            self.travel.refused += 1;
                            self.travel.short = None;
                            self.travel.route.clear();
                            self.note(
                                tick,
                                format!("tunnel step to {next:?} refused"),
                                format!(
                                    "{}; blocked, {} so far, the route searched again",
                                    refused.unwrap_or_else(|| format!(
                                        "the step ended short there {strikes} times"
                                    )),
                                    self.travel.refused
                                ),
                            );
                        }
                    }
                }
            }
        }
        // The progress invariant: nearer on the plane, or the stretches run out.
        let d = flat(feet, target);
        if d < self.travel.best {
            self.travel.best = d;
            self.travel.stalls = 0;
        } else {
            self.travel.stalls += 1;
        }
        if self.travel.stalls > MAX_STALLS {
            self.note(
                tick,
                format!("tunnel toward {what} at {target:?} given up"),
                format!(
                    "no nearer than {} in {} stretches ({} routes, {} stretches, {} cells blocked)",
                    self.travel.best,
                    self.travel.stalls,
                    self.travel.routes,
                    self.travel.segments,
                    self.travel.refused
                ),
            );
            self.travel.target = None;
            self.travel.route.clear();
            self.refuse(target, tick);
            return None;
        }
        let on = self.travel.route.iter().position(|c| *c == feet);
        let at = match on {
            Some(i) if i + 1 < self.travel.route.len() => i,
            Some(_) | None => {
                // The target and the bricks round it: within reach of any is the fortress.
                let goals: Vec<Cell> = std::iter::once(target)
                    .chain(
                        world::stage::bricks_near(w, crate::FORTRESS_CHUNKS)
                            .into_iter()
                            .filter(|b| {
                                bricks
                                    && *b != target
                                    && flat(*b, target) <= GOAL_SPREAD
                                    && (b.1 - target.1).abs() <= 2 * GOAL_SPREAD
                            })
                            .take(GOALS - 1),
                    )
                    .collect();
                let lay = stairs::lay_item(w).is_some();
                let blocked = if self.travel.paced.is_empty() {
                    std::borrow::Cow::Borrowed(&self.travel.blocked)
                } else {
                    let mut all = self.travel.blocked.clone();
                    all.extend(self.travel.paced.iter().filter(|c| **c != feet));
                    std::borrow::Cow::Owned(all)
                };
                let limits = Limits {
                    footprint: self.travel.footprint,
                    open_cheap: self.travel.open_cheap,
                    max_y: self.travel.max_y,
                    // >>> Q6
                    cover: self.travel.cover == Some(target),
                    // <<< Q6
                    // >>> Q8
                    bricks_wall: self.ender.phase == crate::endermen::EnderPhase::Home,
                    feet_in: self.travel.feet_in == Some(target),
                    // <<< Q8
                };
                let Some(r) = route_keeping(w, feet, &goals, &blocked, lay, MAX_NODES, limits)
                else {
                    self.note(
                        tick,
                        format!("no tunnel route toward {what} at {target:?}"),
                        format!(
                            "from {feet:?}, {} cells blocked; refused a while",
                            self.travel.blocked.len()
                        ),
                    );
                    self.travel.target = None;
                    self.travel.route.clear();
                    self.refuse(target, tick);
                    return None;
                };
                self.travel.routes += 1;
                self.expanded += u64::from(r.expanded);
                let top = r.cells.iter().map(|c| c.1).max().unwrap_or(feet.1);
                let end = r.cells.last().copied().unwrap_or(feet);
                self.note(
                    tick,
                    format!(
                        "tunnel route {} toward {what} at {target:?}: {} steps",
                        self.travel.routes,
                        r.cells.len().saturating_sub(1)
                    ),
                    format!(
                        "{} at {end:?}, up to y {top}, {} nodes, {} cells blocked{}",
                        if r.found {
                            "ends within reach"
                        } else {
                            "ends short (the nearest found)"
                        },
                        r.expanded,
                        self.travel.blocked.len(),
                        {
                            let mut more = String::new();
                            if r.down_refused > 0 {
                                more.push_str(&format!(
                                    "; {} stairs down refused in the fortress footprint",
                                    r.down_refused
                                ));
                            }
                            if r.lava_refused > 0 {
                                more.push_str(&format!(
                                    "; {} steps down into the lava sea (under y {LAVA_FLOOR_Y}) refused",
                                    r.lava_refused
                                ));
                            }
                            more
                        }
                    ),
                );
                self.travel.route = r.cells;
                if self.travel.route.len() < 2 {
                    return None;
                }
                0
            }
        };
        let stretch: Vec<Cell> = self
            .travel
            .route
            .iter()
            .skip(at)
            .take(STRETCH + 1)
            .copied()
            .collect();
        self.travel.began = Some(at);
        self.travel.segments += 1;
        self.note(
            tick,
            format!("tunnel {} toward {what} at {target:?}", phase(&stretch)),
            format!(
                "{why}; step {at} of {}, y {}, {d} blocks off on the plane",
                self.travel.route.len().saturating_sub(1),
                feet.1
            ),
        );
        Some(Task::Stairs(Box::new(Stairs::along(stretch, tick))))
    }
}
