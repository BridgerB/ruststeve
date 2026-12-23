//! A failed cast gives up its frame's place before its lava (docs/problems/lean-gate.md wall
//! 10): `cast::keeps_lava` over the origins of the casts that failed and kept theirs.

use plan::cast;
use plan::cast_site::CastSiteRules;

#[test]
fn the_first_failures_beside_a_lava_keep_it() {
    let origin = (95, -54, -28);
    assert!(cast::keeps_lava(&[], origin, 2));
    // One failure nine blocks off, beside the same lava: one more frame.
    assert!(cast::keeps_lava(&[(88, -54, -34)], origin, 2));
    // Two: the lava is given up whole, as every failure was before.
    assert!(!cast::keeps_lava(
        &[(88, -54, -34), (95, -54, -28)],
        origin,
        2
    ));
}

#[test]
fn failures_beside_another_lava_do_not_count() {
    let origin = (95, -54, -28);
    // 18 blocks off: past cast::GIVE_UP_RADIUS (16).
    let far = 113;
    assert!(cast::keeps_lava(
        &[(far, -54, -28), (far, -54, -20)],
        origin,
        2
    ));
}

#[test]
fn no_retries_is_the_old_rule() {
    assert!(!cast::keeps_lava(&[], (0, 0, 0), 0));
}

#[test]
fn the_compiled_rules_keep_a_lava_through_two_failures() {
    let r = CastSiteRules::compiled().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r.cast_retries, 2);
    // Past a frame's own width, short of a pool's far side (4 to 9 from the lava).
    assert!(r.cast_retry_radius >= 4.0 && r.cast_retry_radius < cast::GIVE_UP_RADIUS);
}
