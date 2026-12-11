//! #324 (docs/problems/ready-smelt.md): a remembered furnace far off is left behind when a
//! furnace is held, so the bot places one where it stands instead of walking to it through water.

use plan::{FURNACE_FAR, furnace_left_behind};

#[test]
fn a_far_furnace_is_left_behind_only_with_one_held() {
    assert!(furnace_left_behind(45.0, 1, false), "45 off with one held");
    assert!(
        !furnace_left_behind(45.0, 0, false),
        "none held: walk to it"
    );
    assert!(
        !furnace_left_behind(FURNACE_FAR, 5, false),
        "at the limit: near"
    );
    assert!(!furnace_left_behind(6.0, 5, false), "close: used");
    assert!(
        !furnace_left_behind(45.0, 5, true),
        "wet: out of the water first"
    );
}
