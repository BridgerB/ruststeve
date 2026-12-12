//! #258 (docs/problems/nether-idle.md): what counts against the Nether kit's bound (`KIT_TASKS`).
//! Race 48513671662's bots gave the kit up in the middle of a 34-block climb for wood, and at dusk
//! 16 idle ticks did it (race 48571004143), then idled to the cap.

use plan::{KitCount, kit_count};

#[test]
fn an_idle_choice_is_never_counted() {
    // Asked every tick at dusk: 100 idle ticks count nothing, whatever the height.
    for y in [Some(10), Some(70), None] {
        assert_eq!(kit_count(true, false, y, Some(40)), KitCount::Idle);
        assert_eq!(kit_count(true, true, y, None), KitCount::Idle);
    }
}

#[test]
fn a_task_that_began_higher_than_any_before_is_a_rise() {
    assert_eq!(kit_count(false, false, Some(48), Some(42)), KitCount::Rise);
    assert_eq!(kit_count(false, true, Some(48), Some(42)), KitCount::Rise);
    assert_eq!(
        kit_count(false, false, Some(10), None),
        KitCount::Rise,
        "the first task of the kit sets the height"
    );
}

#[test]
fn a_stairs_task_that_did_not_rise_is_not_counted() {
    assert_eq!(kit_count(false, true, Some(42), Some(42)), KitCount::Stairs);
    assert_eq!(kit_count(false, true, Some(30), Some(42)), KitCount::Stairs);
}

#[test]
fn any_other_task_begun_without_a_rise_counts() {
    assert_eq!(
        kit_count(false, false, Some(42), Some(42)),
        KitCount::Counted
    );
    assert_eq!(kit_count(false, false, None, Some(42)), KitCount::Counted);
}
