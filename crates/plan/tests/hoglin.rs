//! Fortress-search wall 26 (#218, `plan::hoglin`): a seen hoglin is hunted for pork while the
//! bot is healthy and short of food, a bounded number of times; never under the engage line.

use plan::hoglin::{HOGLIN_FOOD, HOGLIN_HUNTS, hunt_allowed};

#[test]
fn a_hoglin_is_hunted_only_healthy_and_short_of_food() {
    // Race 48177559505: 20 health, no food held, two hoglins 31 off: hunted.
    assert!(hunt_allowed(20.0, 18.0, 0, 0));
    assert!(hunt_allowed(18.0, 18.0, HOGLIN_FOOD - 1, HOGLIN_HUNTS - 1));
    assert!(!hunt_allowed(17.9, 18.0, 0, 0), "under the engage line");
    assert!(!hunt_allowed(6.9, 18.0, 0, 0), "at the danger line: never");
    assert!(
        !hunt_allowed(20.0, 18.0, HOGLIN_FOOD, 0),
        "food enough held"
    );
    assert!(
        !hunt_allowed(20.0, 18.0, 0, HOGLIN_HUNTS),
        "the hunts spent"
    );
}
