//! "Exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md, generality item gen-xray).
//!
//! Before this module, a block counted as exposed when any neighbour was open (air, water, any
//! cell that is not a full block), read from the loaded chunk data. The air inside a pocket
//! sealed in rock is open to its own neighbours, so a sealed cave's air counted as seen, and an
//! ore whose only open neighbour was that air counted as exposed for every mine row: X-ray.
//!
//! Here a cell counts as seen only when a source admits it (`memory::sight::admit`, the rule
//! memory's own sightings follow too): a ray from the bot's eye through the world's actual cells
//! that stops on it or on one of its faces; the eye's flood, its open side joined to the eye's
//! cell through open cells (at most `BUDGET` cells: a face round a corner of the bot's own
//! tunnel); or the bot's trail, cells it stood in or beside and cells its rays reached before
//! (`memory::sight::Trail`, kept by the world). A pocket sealed in rock is never joined and never
//! in a ray; a ravine floor open to the sky is seen only once a ray reached it.

use data::BlockKind;
use memory::sight;
use world::{BlockPos, World};

use crate::path::Cell;

/// Cells one flood may take before it answers "unseen" (`memory::sight::BUDGET`,
/// config/seen.toml).
pub const BUDGET: usize = sight::BUDGET;

/// Ore candidates one `exposed_near` call may judge before it stops looking: the judgement is
/// bounded per call, not only per cell (config/seen.toml `[plan] searches`).
pub const SEARCHES: usize = 24;

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

/// A cell the flood runs through: loaded and no full block (air, cave air, water, plants).
pub fn open(w: &World, c: Cell) -> bool {
    sight::open(w.state_at(BlockPos::new(c.0, c.1, c.2)))
}

/// The eye, and the feet's and the eye's cells: where every flood ends.
pub fn eye(w: &World) -> Option<([f64; 3], [Cell; 2])> {
    let b = w.body?;
    let e = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
    if !sight::in_bounds(e) {
        return None;
    }
    Some((e, [crate::path::feet_cell(b.pos), sight::cell_of(e)]))
}

/// The source that admits the cell at `c` as seen, if one does (`memory::sight::admit`: the
/// trail, then rays, then the flood). No body, no eye: the trail only.
pub fn source(w: &World, c: Cell) -> Option<sight::Source> {
    let dim = w.dimension.as_ref().map_or("", |d| d.name.as_str());
    let (e, goals, live) = match eye(w) {
        Some((e, goals)) => (e, goals, true),
        None => ([0.0; 3], [c; 2], false),
    };
    let at = |c: Cell| w.state_at(BlockPos::new(c.0, c.1, c.2));
    let judge = sight::Eye {
        at: &at,
        eye: e,
        goals,
        trail: w.memory.trail(),
        dimension: dim,
        rays: live,
        flood: live,
    };
    sight::admit(&judge, c)
}

/// Whether the block at `c` shows a face to the bot: a source admits it.
pub fn exposed(w: &World, c: Cell) -> bool {
    source(w, c).is_some()
}

/// The kind at a cell when the bot could have seen it (`cast::seen`'s rule since gen-xray): a
/// source admits it (`source`).
pub fn seen(w: &World, c: Cell) -> Option<BlockKind> {
    let k = kind(w, c)?;
    source(w, c).map(|_| k)
}
