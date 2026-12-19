//! The tunnel's target and its dimension (config/route.toml travel_target_by_dimension;
//! plan::tunnel::target_held).

use plan::tunnel::target_held;

const OVER: Option<&str> = Some("minecraft:overworld");
const NETHER: Option<&str> = Some("minecraft:the_nether");

/// The 9 PM sprint of Dec 18 (run 50441731016, rs-l02-b10): a target set in the overworld for a
/// heard spider was the fortress search's "brick held" in the Nether.
#[test]
fn a_target_is_held_only_in_the_dimension_it_was_set_in() {
    assert!(target_held(NETHER, NETHER, true));
    assert!(target_held(OVER, OVER, true));
    assert!(!target_held(OVER, NETHER, true));
    assert!(!target_held(NETHER, OVER, true));
    // The dimension not known now: not the one it was set in.
    assert!(!target_held(OVER, None, true));
}

#[test]
fn a_target_with_no_dimension_kept_and_the_switch_off_are_as_before() {
    // Set before the dimension was recorded: held.
    assert!(target_held(None, NETHER, true));
    assert!(target_held(None, None, true));
    // The switch off: held whatever it was set in.
    assert!(target_held(OVER, NETHER, false));
}

#[test]
fn the_switch_ships_off() {
    // world::stage::ROUTE_TRAVEL_BY_DIMENSION reads this line at compile time.
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/route.toml"
    ))
    .unwrap();
    assert!(text.contains("\ntravel_target_by_dimension = false"));
}
