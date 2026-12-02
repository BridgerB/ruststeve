//! Structure markers seen as a column arrives (issue 84, brain/ruststeve/design/structures.md):
//! a column's sections tested by palette (`memory::structures::is_marker`), each marker cell
//! with an open face judged by the seen rule (`World::seen_by`, gen-xray) and kept only through
//! `Seen::check`, the shared seen path. A face no source sees now waits on the signs' pending
//! list for a look round's ray, which comes back through `observe_with`. No X-ray: a marker in
//! rock, or behind it, never enters memory.

use std::sync::Arc;

use memory::Seen;

use crate::{BlockPos, ChunkPos, World};

impl World {
    /// A column's marker cells, sections tested by palette first; a kind whose record in the
    /// column is full (`memory::structures::MARKERS_KEPT`) is skipped. Neighbours inside the
    /// section are read from it directly.
    pub(crate) fn observe_column_markers(
        &mut self,
        at: ChunkPos,
        column: &Arc<protocol::chunk::Column>,
    ) {
        let Some(dim) = self.dimension.as_ref().map(|d| d.name.clone()) else {
            return;
        };
        let (bx, bz) = (at.x * 16, at.z * 16);
        for (si, section) in column.sections.iter().enumerate() {
            if !section
                .blocks
                .may_contain(|s| memory::structures::is_marker(&dim, s))
            {
                continue;
            }
            let by = column.min_y + 16 * si as i32;
            for i in 0..4096usize {
                let Some(state) = section
                    .blocks
                    .get(i)
                    .filter(|s| memory::structures::is_marker(&dim, *s))
                else {
                    continue;
                };
                let Some(kind) = data::block_of_state(state) else {
                    continue;
                };
                if self.memory.markers_full(&dim, at.x, at.z, kind) {
                    continue;
                }
                let (lx, lz, ly) = ((i & 15) as i32, ((i >> 4) & 15) as i32, (i >> 8) as i32);
                let cell = (bx + lx, by + ly, bz + lz);
                let neighbours = memory::neighbours(cell).map(|(x, y, z)| {
                    let (nx, ny, nz) = (x - bx, y - by, z - bz);
                    if (0..16).contains(&nx) && (0..16).contains(&ny) && (0..16).contains(&nz) {
                        section.blocks.get(protocol::chunk::block_index(nx, ny, nz))
                    } else {
                        self.state_at(BlockPos::new(x, y, z))
                    }
                });
                // Planks with no water beside are no wreck: no ray is spent on them.
                if !memory::structures::wants(&dim, state, &neighbours)
                    || !neighbours.iter().any(|n| memory::sight::open(*n))
                {
                    continue;
                }
                // The load's rays go to the ores first: a marker spends them only while half are
                // left, else it waits for the look round.
                if self.sight_rays_spent + memory::structures::MARKER_RAYS_LEFT
                    >= memory::sight::LOAD_RAYS
                {
                    self.pend(cell, true, memory::sight::Pending::Sign);
                    self.memory.marker_deferred();
                    continue;
                }
                let seen_by = self.seen_by(cell, true);
                self.pend(cell, seen_by.is_none(), memory::sight::Pending::Sign);
                if let Some(seen) = Seen::check(&dim, cell, state, neighbours, seen_by) {
                    self.memory
                        .record_marker(&seen, neighbours, self.session.server_ticks);
                }
            }
        }
    }
}
