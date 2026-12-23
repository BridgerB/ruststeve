//! docs/problems/warden.md wall 2: sculk seen marks a place, and feet near a kept place leave
//! its level: stairs up until `SCULK_RISE` over it, a level tunnel away in the band over that,
//! nothing past `SCULK_AWAY` on the plane or over the band. Pure choices over the places kept.

use plan::warden::{Leave, SCULK_AWAY, SCULK_BAND, SCULK_RISE, sculk_known, sculk_leave};

const PLACE: (i32, i32, i32) = (0, -40, 0);

#[test]
fn no_place_kept_asks_nothing() {
    assert_eq!(sculk_leave(&[], (10, -45, 0)), None);
}

#[test]
fn feet_at_the_places_level_climb() {
    assert_eq!(sculk_leave(&[PLACE], (10, -45, 0)), Some(Leave::Up(PLACE)));
    assert_eq!(sculk_leave(&[PLACE], (10, -40, -7)), Some(Leave::Up(PLACE)));
    // One under the rise still climbs.
    let y = PLACE.1 + SCULK_RISE - 1;
    assert_eq!(sculk_leave(&[PLACE], (3, y, 3)), Some(Leave::Up(PLACE)));
}

#[test]
fn feet_in_the_band_tunnel_level_away_on_the_longer_axis() {
    let y = PLACE.1 + SCULK_RISE;
    assert_eq!(
        sculk_leave(&[PLACE], (10, y, 3)),
        Some(Leave::Away(PLACE, (1, 0)))
    );
    assert_eq!(
        sculk_leave(&[PLACE], (-10, y, 3)),
        Some(Leave::Away(PLACE, (-1, 0)))
    );
    assert_eq!(
        sculk_leave(&[PLACE], (2, y + SCULK_BAND - 1, -9)),
        Some(Leave::Away(PLACE, (0, -1)))
    );
    // Right over the place: east, a heading all the same.
    assert_eq!(
        sculk_leave(&[PLACE], (0, y, 0)),
        Some(Leave::Away(PLACE, (1, 0)))
    );
}

#[test]
fn over_the_band_or_past_the_distance_asks_nothing() {
    let y = PLACE.1 + SCULK_RISE + SCULK_BAND;
    assert_eq!(sculk_leave(&[PLACE], (10, y, 3)), None);
    assert_eq!(sculk_leave(&[PLACE], (SCULK_AWAY + 1, -45, 0)), None);
    assert_eq!(sculk_leave(&[PLACE], (0, -45, -SCULK_AWAY - 1)), None);
    // At the distance itself the place still holds.
    assert_eq!(
        sculk_leave(&[PLACE], (SCULK_AWAY, -45, 0)),
        Some(Leave::Up(PLACE))
    );
}

#[test]
fn the_nearest_place_on_the_plane_decides() {
    let far = (40, -20, 0);
    // 10 from PLACE, 30 from `far`: PLACE decides, though `far` is nearer in height.
    assert_eq!(
        sculk_leave(&[far, PLACE], (10, -16, 0)),
        Some(Leave::Away(PLACE, (1, 0)))
    );
    // 5 from `far`: it decides, and the feet are under its rise.
    assert_eq!(
        sculk_leave(&[far, PLACE], (35, -16, 0)),
        Some(Leave::Up(far))
    );
}

#[test]
fn a_place_is_known_within_the_distance_on_the_plane() {
    assert!(sculk_known(&[PLACE], (SCULK_AWAY, 10, -SCULK_AWAY)));
    assert!(!sculk_known(&[PLACE], (SCULK_AWAY + 1, -40, 0)));
    assert!(!sculk_known(&[], PLACE));
}
