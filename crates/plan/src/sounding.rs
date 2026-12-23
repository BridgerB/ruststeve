//! The lava hunt's sounding cut (docs/problems/lean-gate.md wall 9). A level tunnel at the lava
//! sea's feet height cuts y -54 and -53 and walks a floor at y -55; lava bodies under that floor
//! are never opened (race 51187710987: rs-l03-b00 stood two blocks over 175 lava cells 1,840
//! ticks into a 43,760-tick search). Once a stand, before the next tunnel, the floor block behind
//! the feet is dug: lava under it then shows a face and the cast takes it as any seen lava. The
//! cut is blind, like the tunnel's own; nothing unseen is acted on.

use data::BlockKind;

pub type Cell = (i32, i32, i32);

/// The cell a sounding digs: the floor block behind the feet along the tunnel's heading. The
/// feet never stand over it, and lava under it cannot rise to them.
pub fn cell(feet: Cell, dir: (i32, i32)) -> Cell {
    (feet.0 - dir.0, feet.1 - 1, feet.2 - dir.1)
}

/// Is a sounding due at this stand? With the switch on, the lava hunt's own tunnel (`lava_row`)
/// at its depth, none made from these feet yet, and rock to dig there.
pub fn due(
    on: bool,
    lava_row: bool,
    feet: Cell,
    last: Option<Cell>,
    there: Option<BlockKind>,
) -> bool {
    on && lava_row && last != Some(feet) && diggable(there)
}

/// Rock, not air or a fluid (an open cell or lava there already shows what is under).
fn diggable(k: Option<BlockKind>) -> bool {
    !matches!(
        k,
        None | Some(
            BlockKind::Air
                | BlockKind::CaveAir
                | BlockKind::VoidAir
                | BlockKind::Water
                | BlockKind::Lava
                | BlockKind::Bedrock
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_is_the_floor_behind_the_feet() {
        assert_eq!(cell((10, -54, 5), (1, 0)), (9, -55, 5));
        assert_eq!(cell((10, -54, 5), (0, -1)), (10, -55, 6));
    }

    #[test]
    fn a_stand_is_sounded_once_and_only_on_the_lava_hunts_tunnel() {
        let feet = (10, -54, 5);
        let rock = Some(BlockKind::Deepslate);
        assert!(due(true, true, feet, None, rock));
        assert!(
            due(true, true, feet, Some((4, -54, 5)), rock),
            "a new stand"
        );
        assert!(!due(true, true, feet, Some(feet), rock), "sounded here");
        assert!(!due(false, true, feet, None, rock), "the switch off");
        assert!(!due(true, false, feet, None, rock), "another row's tunnel");
        assert!(
            !due(true, true, feet, None, Some(BlockKind::Air)),
            "open already"
        );
        assert!(!due(true, true, feet, None, Some(BlockKind::Lava)));
        assert!(!due(true, true, feet, None, None), "not loaded");
    }
}
