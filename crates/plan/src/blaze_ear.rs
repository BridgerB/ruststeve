//! The spawner search by ear (fx-nether, docs/problems/fortress-search.md wall 23): a blaze heard
//! out of sight is where to look next. A player finds a fortress's spawner by following its
//! corridors toward the blazes' breathing and crackle; the server sends a sound only within 16
//! blocks of a full-volume source, and the client hears it from where it was made. No X-ray:
//! only what the bot's own ears were sent (`World::sounds`), never an unseen block.
//!
//! On the far-stronghold fortress snapshot (race 47668462141 lane 3) every bot capped at the
//! fortress after 4 to 38 corridor walks to bricks never seeing the spawner, while 4 of 8 heard
//! blazes 9 to 16 blocks off (race 47739319311: 59 `entity.blaze.*` sounds), and walked on to
//! the next brick.

use world::World;

use crate::path::Cell;

/// A sound older than this is no lead: a blaze drifts, and a minute's walk is long enough to have
/// reached where it was (the sounds kept, `world::SOUNDS_KEPT`, are the newest 64 of every kind).
pub const HEARD_TICKS: u64 = 1_200;
/// Every blaze sound counts: its breath (`ambient`), its burning, its shot, its hurt and death.
pub const BLAZE_PREFIX: &str = "entity.blaze.";

/// The newest blaze sound heard within `HEARD_TICKS` of `tick` with a place, as the cell it came
/// from, that `skip` does not rule out (stood near, refused or tried). Pure.
pub fn heard_blaze(w: &World, tick: u64, skip: &dyn Fn(Cell) -> bool) -> Option<Cell> {
    w.sounds
        .iter()
        .rev()
        .filter(|h| h.name.starts_with(BLAZE_PREFIX))
        .filter(|h| tick.saturating_sub(h.at_tick) <= HEARD_TICKS)
        .filter_map(|h| h.pos)
        .map(crate::path::feet_cell)
        .find(|c| !skip(*c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::Heard;

    fn heard(at_tick: u64, name: &str, pos: Option<[f64; 3]>) -> Heard {
        Heard {
            at_tick,
            name: name.to_owned(),
            pos,
            entity: None,
            volume: 1.0,
        }
    }

    #[test]
    fn the_newest_blaze_heard_is_the_lead() {
        let mut w = World::new();
        w.sounds = vec![
            heard(100, "entity.blaze.ambient", Some([10.5, 64.2, 3.5])),
            heard(
                150,
                "entity.zombified_piglin.ambient",
                Some([0.5, 64.0, 0.5]),
            ),
            heard(200, "entity.blaze.burn", Some([-4.2, 70.0, 8.9])),
            heard(210, "entity.blaze.hurt", None),
        ];
        let none = |_: Cell| false;
        assert_eq!(heard_blaze(&w, 300, &none), Some((-5, 70, 8)));
        // The newest ruled out, the one before it.
        let skip = |c: Cell| c == (-5, 70, 8);
        assert_eq!(heard_blaze(&w, 300, &skip), Some((10, 64, 3)));
        // Too old: no lead.
        assert_eq!(heard_blaze(&w, 200 + HEARD_TICKS + 1, &skip), None);
    }
}
