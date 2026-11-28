//! "Exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md, generality item gen-xray).
//!
//! Before this module, a block counted as exposed when any neighbour was open (air, water, any
//! cell that is not a full block), read from the loaded chunk data. The air inside a pocket
//! sealed in rock is open to its own neighbours, so a sealed cave's air counted as seen, and an
//! ore whose only open neighbour was that air counted as exposed for every mine row: X-ray.
//!
//! Here an open face counts only when its open cell is joined to the bot's eye through open
//! cells: air (or water) the bot is in, or that runs on from it, the way light and sight run. A
//! pocket sealed in rock is never joined. The search is best-first from the face's open cells
//! toward the eye's cell, at most `BUDGET` cells; a search that runs out answers "unseen", so a
//! cost cut can only make the bot see less, never more.
//!
//! An open cell open to the sky (every cell over it open, up to the top of its loaded column)
//! is seen too, joined to the eye or not: it is the world's surface, seen as the bot walks it,
//! never air sealed in rock. Without it a bot shut in its own bunker under the End's floor saw
//! none of the floor it had walked, and every approach to the crystals went (CI 46173188753,
//! five `spikes` tests). Only the face's own open cell is asked, never a cell the search reaches,
//! so a cave or a side pocket off an open shaft stays unseen until joined to the eye.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

use data::BlockKind;
use world::{BlockPos, World};

use crate::path::Cell;

/// Cells one search may take before it answers "unseen". A cave's way to the eye is tens of
/// cells when the face is in view (48 blocks off, the farthest anything is sought, is about 60
/// cells best-first in the open); a sealed pocket ends the search when its last cell is taken, a
/// sealed cave bigger than this when the budget is spent.
pub const BUDGET: usize = 512;

/// Ore candidates whose faces one `exposed_near` call may search before it stops looking: the
/// search is bounded per call, not only per cell.
pub const SEARCHES: usize = 24;

/// Cells a sky scan climbs at most: the tallest column vanilla loads, the overworld's 384 (its
/// dimension type: min_y -64, height 384). The scan ends sooner at the first full block or at
/// the top of the loaded column.
pub const SKY_SCAN: i32 = 384;

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

/// A cell sight runs through: loaded and no full block (air, cave air, water, plants, glass).
pub fn open(w: &World, c: Cell) -> bool {
    let k = kind(w, c);
    k.is_some()
        && k.and_then(data::generated::shapes::collision) != Some(data::types::Collision::Full)
}

/// The eye's cell and the feet's: where every search ends.
pub fn eye_cells(w: &World) -> Option<[Cell; 2]> {
    let b = w.body?;
    let (x, y, z) = crate::path::feet_cell(b.pos);
    let ey = (b.pos[1] + physics::EYE_HEIGHT).floor() as i32;
    Some([(x, y, z), (x, ey, z)])
}

/// Whether any of `from` (open cells) is seen: joined to the eye through open cells
/// (`to_eye`), or itself open to the sky (`sky`). No body, no eye: nothing is seen.
pub fn joined(w: &World, from: &[Cell]) -> bool {
    w.body.is_some() && (to_eye(w, from) || from.iter().any(|c| sky(w, *c)))
}

/// Whether the open cell `c` is open to the sky: every cell over it open up to the top of its
/// loaded column (at most `SKY_SCAN`). A cell sealed in rock, or under any full block, is not.
pub fn sky(w: &World, c: Cell) -> bool {
    if !open(w, c) {
        return false;
    }
    for dy in 1..=SKY_SCAN {
        let up = (c.0, c.1 + dy, c.2);
        if kind(w, up).is_none() {
            return true;
        }
        if !open(w, up) {
            return false;
        }
    }
    false
}

/// Whether any of `from` (open cells) is joined to the eye through open cells, best-first by
/// distance to the eye, at most `BUDGET` cells taken.
pub fn to_eye(w: &World, from: &[Cell]) -> bool {
    let Some(goals) = eye_cells(w) else {
        return false;
    };
    let h = |c: Cell| {
        goals
            .iter()
            .map(|g| (g.0 - c.0).abs() + (g.1 - c.1).abs() + (g.2 - c.2).abs())
            .min()
            .unwrap_or(0)
    };
    let mut seen: BTreeSet<Cell> = BTreeSet::new();
    let mut heap: BinaryHeap<Reverse<(i32, Cell)>> = BinaryHeap::new();
    for c in from.iter().copied().filter(|c| open(w, *c)) {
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
        for n in memory::neighbours(c) {
            if !seen.contains(&n) && open(w, n) {
                seen.insert(n);
                heap.push(Reverse((h(n), n)));
            }
        }
    }
    false
}

/// Whether the block at `c` shows a face to the bot: an open neighbour seen (`joined`).
pub fn exposed(w: &World, c: Cell) -> bool {
    let faces: Vec<Cell> = memory::neighbours(c)
        .into_iter()
        .filter(|n| open(w, *n))
        .collect();
    !faces.is_empty() && joined(w, &faces)
}

/// The kind at a cell when the bot could have seen it: a face of it is open to air joined to the
/// eye or open to the sky (`cast::seen`'s rule since gen-xray). An open cell is seen when it is
/// joined itself.
pub fn seen(w: &World, c: Cell) -> Option<BlockKind> {
    let k = kind(w, c)?;
    let mut from: Vec<Cell> = memory::neighbours(c)
        .into_iter()
        .filter(|n| open(w, *n))
        .collect();
    if from.is_empty() {
        return None;
    }
    if open(w, c) {
        from.push(c);
    }
    joined(w, &from).then_some(k)
}
