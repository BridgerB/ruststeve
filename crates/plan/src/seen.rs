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

// >>> sight (issue 76, the sight rule): an entity is a target only when seen.
/// The farthest a player hears a mob through rock, in blocks: the 26.1.2 jar's
/// `SoundEvent.getRange` (16.0, times the volume over 1; a mob's sounds play at volume 1 or
/// under), config/seen.toml `[entity] hearing`. Used only for the safety exemption: a mob unseen
/// within it may be defended against in place, walled off or fled from, never walked to.
pub const HEARING: f64 = 16.0;

/// Whether the bot sees the entity (the sight rule, the same as the blocks'): the cell it stands
/// in or the one over it admitted by a source (`source`: the trail, the eye's rays, the flood).
/// Every target picker (a hunt, a food animal, an enderman to anger, a foe chosen at range, an
/// item walked to) asks this before it chooses an entity as a goal. It lives here beside
/// `source` because memory cannot depend on plan; there is one helper. An item from the bot's
/// own act (its kill's drops, a block it broke, an eye it threw) is known without it.
pub fn entity_seen(w: &World, e: &world::Entity) -> bool {
    let f = crate::path::feet_cell(e.pos);
    // No column held at the entity's cell (a hand-built test world with no chunks; in a race the
    // server tracks entities only within the loaded view): no block known that could hide it, so
    // nothing to judge, and it is not refused. Sealed means sealed by blocks the world holds.
    if kind(w, f).is_none() {
        return true;
    }
    source(w, f).is_some() || source(w, (f.0, f.1 + 1, f.2)).is_some()
}

/// `entity_seen` by entity id; false when the world does not hold it.
pub fn entity_id_seen(w: &World, id: i32) -> bool {
    w.entities.get(&id).is_some_and(|e| entity_seen(w, e))
}
// <<< sight

// >>> sight (issue 76): the refusal note, once per entity.
/// Entities on record as refused for want of sight: the newest kept.
pub const UNSEEN_KEPT: usize = 64;

impl crate::Plan {
    /// Every live entity `pick` would take within `radius` that the bot does not see
    /// (`entity_seen`), noted once each: "not in sight, never a target: <Kind> <id>" with how far
    /// off and how far under or over the feet. Judged every 20 ticks (the look round's rhythm,
    /// config/seen.toml `[look] every`), so the cost stays off most ticks.
    pub fn note_unseen(
        &mut self,
        w: &World,
        tick: u64,
        radius: f64,
        what: &str,
        pick: &dyn Fn(&world::Entity) -> bool,
    ) {
        if !tick.is_multiple_of(sight::LOOK_EVERY) {
            return;
        }
        let Some(b) = w.body else {
            return;
        };
        let d = |p: [f64; 3]| {
            (0..3)
                .map(|i| (p[i] - b.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let fresh: Vec<(i32, data::EntityKind, f64, f64)> = w
            .entities
            .iter()
            .filter(|(id, e)| !e.dead && !self.unseen_targets.contains(id) && pick(e))
            .filter(|(_, e)| d(e.pos) <= radius)
            .filter(|(_, e)| !entity_seen(w, e))
            .map(|(id, e)| (*id, e.kind, d(e.pos), b.pos[1] - e.pos[1]))
            .collect();
        for (id, kind, off, below) in fresh {
            self.unseen_targets.push(id);
            if self.unseen_targets.len() > UNSEEN_KEPT {
                self.unseen_targets.remove(0);
            }
            let (amount, way) = if below >= 0.0 {
                (below, "below")
            } else {
                (-below, "over")
            };
            self.note(
                tick,
                format!("not in sight, never a target: {kind:?} {id}"),
                format!("{what}; {off:.0} off, {amount:.0} {way} the feet"),
            );
        }
    }
}
// <<< sight
