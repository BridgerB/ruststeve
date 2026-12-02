//! The notes of a snapshot's seeded memory (gen-seeded, brain/ruststeve/decisions/strict-no-xray.md).
//! A race seeds a snapshot's memory at the run's start, and a snapshot from before the seen rule
//! held sightings no source ever admitted (spawners deep in rock: probe 46229738153 on race
//! 46220689423). `memory::Memory::distrust_seeded` keeps them out of every index; this says so
//! in the ledger: one summary note, the cells held, each cell a source of this run admits, and
//! the count left at the run's end (`Plan::close`).

use world::World;

use crate::Plan;

/// Per-cell "untrusted" notes at seed, the first ones: an old snapshot's memory holds thousands
/// of sightings, and a note each in one tick would bury the ledger; the summary counts them all.
pub const SEED_NOTES: usize = 64;

/// What the planner has noted of the seeded memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SeededNotes {
    /// Admitted seeded cells already noted (`Memory::admitted_seeded`); `None` until the seed's
    /// summary is noted.
    pub told: Option<usize>,
    /// Seeded cells still untrusted as of the last tick, for the run's close note.
    pub left: usize,
}

fn kind_name(kind: Option<data::BlockKind>) -> String {
    kind.map_or_else(|| "unknown block".to_owned(), |k| format!("{k:?}"))
}

impl Plan {
    /// The seeded memory's notes, each tick (`step`): the summary and the held cells once, then
    /// each cell a source of this run admits.
    pub(crate) fn seeded_watch(&mut self, w: &World) {
        let Some(c) = w.memory.seed_counts() else {
            return;
        };
        if self.seeded.told.is_none() {
            self.note(
                w.ticks,
                format!(
                    "memory: seeded memory: {} sightings, {} sources, {} signs untrusted until seen; \
                     {} lit portals trusted (own or another bot's: the bot's own trail within {} of \
                     the frame), {} lit portals untrusted; {} opened chests trusted",
                    c.sightings,
                    c.sources,
                    c.signs,
                    c.portals_trusted,
                    memory::PORTAL_TRAIL_NEAR,
                    c.portals_untrusted,
                    c.chests_trusted
                ),
                "a snapshot's sightings may predate the seen rule: no planner acts on one until a \
                 source of this run admits it"
                    .to_owned(),
            );
            let held = w.memory.untrusted_cells();
            let more = held.len().saturating_sub(SEED_NOTES);
            for s in held.into_iter().take(SEED_NOTES) {
                self.note(
                    w.ticks,
                    format!(
                        "memory: seeded sighting untrusted ({} at {:?}, not seen yet this run)",
                        kind_name(s.kind),
                        s.pos
                    ),
                    s.dimension,
                );
            }
            if more > 0 {
                self.note(
                    w.ticks,
                    format!("memory: seeded sightings untrusted: {more} more"),
                    format!("the first {SEED_NOTES} are noted one by one"),
                );
            }
            self.seeded.told = Some(0);
        }
        let from = self.seeded.told.unwrap_or(0);
        let admitted: Vec<memory::SeededCell> = w
            .memory
            .admitted_seeded()
            .iter()
            .skip(from)
            .cloned()
            .collect();
        for s in &admitted {
            self.note(
                w.ticks,
                format!(
                    "memory: seeded sighting admitted ({} at {:?})",
                    kind_name(s.kind),
                    s.pos
                ),
                s.dimension.clone(),
            );
        }
        self.seeded.told = Some(from + admitted.len());
        self.seeded.left = w.memory.untrusted_len();
    }
}
