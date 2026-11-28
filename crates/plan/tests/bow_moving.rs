//! Issue 76 (the bow against mobs): the aim at a moving target, led by its seen velocity over
//! the arrow's flight, the flight checked against the box where it is each tick. Open air
//! unless a test builds a wall; the feet at (0.5, 64, 0.5).

use data::EntityKind;
use plan::bow::{self, Body, Miss};

const FEET: [f64; 3] = [0.5, 64.0, 0.5];

fn open(_: (i32, i32, i32)) -> bool {
    false
}

fn skeleton() -> Body {
    bow::body_of(EntityKind::Skeleton).expect("a skeleton's box")
}

/// Whether the arrow shot along `yaw`, `pitch` meets the box (no margin) of `body` at feet
/// `pos` moving at `vel`, the box `i + 1` ticks on at the arrow's tick `i`.
fn meets(yaw: f64, pitch: f32, pos: [f64; 3], vel: [f64; 3], body: Body) -> bool {
    let d = bow::direction(yaw, f64::from(pitch));
    let v = [d[0] * bow::SPEED, d[1] * bow::SPEED, d[2] * bow::SPEED];
    let pts = bow::fly(bow::start(FEET), v, 60);
    pts.windows(2).enumerate().any(|(i, s)| {
        let t = f64::from(u32::try_from(i + 1).unwrap_or(0));
        let at = [
            pos[0] + vel[0] * t,
            pos[1] + vel[1] * t,
            pos[2] + vel[2] * t,
        ];
        let (lo, hi) = bow::body_box(at, body, 0.0);
        bow::segment_box(s[0], s[1], lo, hi).is_some()
    })
}

#[test]
fn the_boxes_are_the_jars() {
    let s = skeleton();
    assert!(
        (s.half - 0.3).abs() < 1e-6 && (s.height - 1.99).abs() < 1e-6,
        "{s:?}"
    );
    let b = bow::body_of(EntityKind::Blaze).expect("a blaze's box");
    assert!(
        (b.half - 0.3).abs() < 1e-6 && (b.height - 1.8).abs() < 1e-6,
        "{b:?}"
    );
    assert_eq!(bow::body_of(EntityKind::EndCrystal), Some(bow::CRYSTAL));
    assert_eq!(bow::body_of(EntityKind::Arrow), None, "not a living type");
}

#[test]
fn a_still_crystal_is_aimed_as_the_crystal_line_aims() {
    let crystal = [8.5, 71.0, 30.5];
    let a = bow::aim(FEET, crystal, &mut open).expect("the crystal line's shot");
    let m = bow::aim_moving(
        FEET,
        crystal,
        [0.0; 3],
        bow::CRYSTAL,
        bow::SAFE_RANGE,
        bow::MAX_RANGE,
        &mut open,
    )
    .expect("the same shot");
    assert_eq!((a.yaw, a.pitch, a.ticks), (m.yaw, m.pitch, m.ticks));
}

#[test]
fn a_still_mob_is_hit_at_its_middle() {
    let pos = [0.5, 64.0, 30.5];
    let a = bow::aim_moving(FEET, pos, [0.0; 3], skeleton(), 0.0, 64.0, &mut open).expect("a shot");
    assert!(a.yaw.abs() < 1e-6, "due south: {}", a.yaw);
    assert!(a.ticks > 5 && a.ticks < 20, "{a:?}");
    assert!(meets(a.yaw, a.pitch, pos, [0.0; 3], skeleton()));
}

#[test]
fn a_walker_crossing_at_4_blocks_a_second_is_led() {
    let pos = [0.5, 64.0, 30.5];
    // East (+x) at 0.2 a tick.
    let vel = [0.2, 0.0, 0.0];
    let still = bow::aim_moving(FEET, pos, [0.0; 3], skeleton(), 0.0, 64.0, &mut open)
        .expect("the still shot");
    let led = bow::aim_moving(FEET, pos, vel, skeleton(), 0.0, 64.0, &mut open).expect("a shot");
    // East is negative yaw; the lead is about atan(0.2 * ticks / 30).
    let want = (0.2 * f64::from(led.ticks) / 30.0).atan().to_degrees();
    assert!(
        led.yaw < -1.0 && (-led.yaw - want).abs() < 1.5,
        "led {:.2}, about -{want:.2}",
        led.yaw
    );
    assert!(meets(led.yaw, led.pitch, pos, vel, skeleton()), "{led:?}");
    assert!(
        !meets(still.yaw, still.pitch, pos, vel, skeleton()),
        "the unled shot passes behind it"
    );
}

#[test]
fn a_blaze_rising_and_falling_is_led_up_and_down() {
    let blaze = bow::body_of(EntityKind::Blaze).expect("a blaze's box");
    let pos = [0.5, 70.0, 20.5];
    let still =
        bow::aim_moving(FEET, pos, [0.0; 3], blaze, 0.0, 64.0, &mut open).expect("the still shot");
    for (vy, higher) in [(0.15, true), (-0.15, false)] {
        let vel = [0.0, vy, 0.0];
        let a = bow::aim_moving(FEET, pos, vel, blaze, 0.0, 64.0, &mut open).expect("a shot");
        // Up is a smaller (more negative) pitch.
        assert_eq!(
            a.pitch < still.pitch,
            higher,
            "{vy}: {a:?} against {still:?}"
        );
        assert!(meets(a.yaw, a.pitch, pos, vel, blaze), "{vy}: {a:?}");
    }
}

#[test]
fn out_of_range_is_no_shot() {
    assert_eq!(
        bow::aim_moving(
            FEET,
            [0.5, 64.0, 80.5],
            [0.0; 3],
            skeleton(),
            0.0,
            64.0,
            &mut open
        ),
        Err(Miss::Far)
    );
    assert_eq!(
        bow::aim_moving(
            FEET,
            [0.5, 64.0, 3.5],
            [0.0; 3],
            skeleton(),
            4.0,
            64.0,
            &mut open
        ),
        Err(Miss::Near)
    );
    // Walking away fast enough that the flight runs past the lead's cap.
    assert_eq!(
        bow::aim_moving(
            FEET,
            [0.5, 64.0, 50.5],
            [0.0, 0.0, 1.0],
            skeleton(),
            0.0,
            200.0,
            &mut open
        ),
        Err(Miss::Far)
    );
}

#[test]
fn a_wall_in_the_flight_is_no_shot() {
    let mut wall = |c: (i32, i32, i32)| c.2 == 15 && (60..=70).contains(&c.1);
    assert!(matches!(
        bow::aim_moving(
            FEET,
            [0.5, 64.0, 30.5],
            [0.2, 0.0, 0.0],
            skeleton(),
            0.0,
            64.0,
            &mut wall
        ),
        Err(Miss::Blocked((_, _, 15)))
    ));
}
