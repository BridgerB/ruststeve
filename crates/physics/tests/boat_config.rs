//! A boat's constants are config/boat.toml's (issue 73), and its motion is checked on hand-built
//! water: the numbers read from the 26.1.2 client jar (probe 46961730374).

use physics::boat::{self, Boat, Keys, Status};
use physics::{Fluid, FluidKind, boat as b};

const CONFIG: &str = include_str!("../../../config/boat.toml");

fn number(section: &str, key: &str) -> f64 {
    let t: toml::Table = toml::from_str(CONFIG).unwrap_or_else(|e| panic!("boat.toml: {e}"));
    let v = t
        .get(section)
        .and_then(|s| s.get(key))
        .unwrap_or_else(|| panic!("config/boat.toml has no [{section}] {key}"));
    v.as_float()
        .or_else(|| v.as_integer().map(|i| i as f64))
        .unwrap_or_else(|| panic!("[{section}] {key} is no number"))
}

#[test]
fn the_constants_are_config_boat_toml() {
    let f32s = [
        ("float", "water_drag", b::WATER_DRAG),
        ("float", "under_water_drag", b::UNDER_WATER_DRAG),
        ("paddle", "turn", b::TURN),
        ("paddle", "turn_push", b::TURN_PUSH),
        ("paddle", "forward_push", b::FORWARD_PUSH),
        ("paddle", "back_push", b::BACK_PUSH),
    ];
    for (s, k, v) in f32s {
        assert_eq!(number(s, k) as f32, v, "{k}");
    }
    let f64s = [
        ("float", "gravity", b::GRAVITY),
        ("float", "under_flowing_gravity", b::UNDER_FLOWING_GRAVITY),
        ("float", "under_water_lift", b::UNDER_WATER_LIFT),
        ("float", "lift_scale", b::LIFT_SCALE),
        ("float", "lift_drag", b::LIFT_DRAG),
        ("float", "landing_rise", b::LANDING_RISE),
        (
            "server",
            "out_of_control_ticks",
            f64::from(b::OUT_OF_CONTROL_TICKS),
        ),
        ("server", "too_quick_sq", b::TOO_QUICK_SQ),
        ("server", "wrongly_sq", b::WRONGLY_SQ),
        ("server", "damage_scale", b::DAMAGE_SCALE),
        ("server", "break_over", b::BREAK_OVER),
    ];
    for (s, k, v) in f64s {
        assert_eq!(number(s, k), v, "{k}");
    }
}

/// A lake: source water at y 62 and below to the bed at 58, its bank a wall of stone from x 30.
fn solid(x: i32, y: i32, _: i32) -> Option<f64> {
    (y <= 58 || x >= 30).then_some(1.0)
}

fn fluid(x: i32, y: i32, _: i32) -> Option<Fluid> {
    (x < 30 && (59..=62).contains(&y)).then_some(Fluid {
        kind: FluidKind::Water,
        level: 0,
    })
}

fn friction(_: i32, _: i32, _: i32) -> Option<f32> {
    Some(0.6)
}

fn run(mut boat: Boat, keys: Keys, ticks: u32) -> Boat {
    for _ in 0..ticks {
        boat = boat::tick(&solid, &fluid, &friction, &boat, keys);
    }
    boat
}

/// Afloat in the lake, at rest.
fn afloat(yaw: f32) -> Boat {
    run(Boat::at([0.5, 62.4, 0.5], yaw), Keys::default(), 200)
}

const FORWARD: Keys = Keys {
    left: false,
    right: false,
    forward: true,
    back: false,
};

#[test]
fn a_boat_floats_still() {
    let at = afloat(0.0);
    assert_eq!(at.status, Some(Status::InWater));
    assert!(at.vel[1].abs() < 1.0e-3, "{:?}", at.vel);
    // A source cell fills 8/9: the bottom is under the surface, the top over it.
    assert!(at.pos[1] < 62.0 + 8.0 / 9.0 && at.pos[1] + b::HEIGHT > 62.0 + 8.0 / 9.0);
}

#[test]
fn forward_paddling_is_eight_blocks_a_second() {
    let at = run(afloat(0.0), FORWARD, 200);
    // v = 0.9 v + 0.04: 0.4 a tick.
    assert!((at.vel[2] - 0.4).abs() < 1.0e-3, "{:?}", at.vel);
    assert!(at.pos[2] > 70.0 && at.pos[0] == 0.5, "{:?}", at.pos);
}

#[test]
fn a_right_key_turns_the_hull_and_the_turn_dies_when_it_is_let_go() {
    let right = Keys {
        right: true,
        ..Keys::default()
    };
    let turned = run(afloat(0.0), right, 10);
    assert!(turned.yaw > 10.0 && turned.turn > 0.0, "{turned:?}");
    let rest = run(turned, Keys::default(), 100);
    assert!(rest.turn.abs() < 1.0e-3 && rest.yaw > turned.yaw);
    assert_eq!(right.paddles(), (true, false));
    assert_eq!(FORWARD.paddles(), (true, true));
}

#[test]
fn a_bank_stops_the_hull() {
    // Yaw -90 is east.
    let at = run(afloat(-90.0), FORWARD, 200);
    assert!(at.horizontal_collision, "{at:?}");
    assert!(
        (at.pos[0] - (30.0 - b::WIDTH / 2.0)).abs() < 1.0e-6,
        "{:?}",
        at.pos
    );
    assert!(boat::fits(&solid, at.pos));
}
