//! A climb begins only when the dragon's closing leaves a window long enough to finish it
//! (fx-end, the director's Dec 11 3:15 PM rule; race 48858982225).

use plan::spikes::{CLIMB_NEAR, window_refusal};

#[test]
fn a_dragon_closing_fast_leaves_no_window_for_a_long_climb() {
    // 60 off closing 0.5 a tick: 40 ticks to CLIMB_NEAR (30 off is 30 blocks = 60 ticks).
    let blocks = 35;
    assert!(window_refusal(60.0, 0.5, blocks).is_some());
}

#[test]
fn a_far_slow_dragon_leaves_the_window() {
    // 100 off closing 0.1 a tick: 700 ticks for a 35 block climb (380 ticks).
    assert_eq!(window_refusal(100.0, 0.1, 35), None);
}

#[test]
fn a_dragon_not_closing_is_no_refusal() {
    assert_eq!(window_refusal(CLIMB_NEAR + 1.0, 0.0, 35), None);
    assert_eq!(window_refusal(CLIMB_NEAR + 1.0, -0.4, 35), None);
}
