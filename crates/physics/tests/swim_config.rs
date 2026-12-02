//! Water's constants are config/swim.toml's (issue 71): the core reads no files, so it mirrors the
//! numbers read from the 26.1.2 client jar (probe 46823358099), and this test holds the two equal.
//! The water scenarios `tests/differential.rs` leaves out (`VANILLA_WATER`) are checked here
//! against the jar's rules instead.

use physics::{
    Body, Controls, FLUID_JUMP_THRESHOLD, Fluid, FluidKind, JUMP_VELOCITY, TOUCH_CONTRACT,
    WATER_ACCELERATION, WATER_DRAG, WATER_GRAVITY, WATER_SWIM_DOWN, WATER_SWIM_UP, step,
    water_height, water_pace_factor,
};

const CONFIG: &str = include_str!("../../../config/swim.toml");

fn number(table: &toml::Table, section: &str, key: &str) -> Result<f64, String> {
    let value = table
        .get(section)
        .and_then(|s| s.get(key))
        .ok_or_else(|| format!("config/swim.toml has no [{section}] {key}"))?;
    value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))
        .ok_or_else(|| format!("[{section}] {key} is not a number"))
}

fn table() -> toml::Table {
    toml::from_str(CONFIG).unwrap_or_else(|e| panic!("config/swim.toml: {e}"))
}

#[test]
fn the_constants_are_config_swim_toml() {
    let t = table();
    let exact = [
        ("state", "deflate", TOUCH_CONTRACT[1]),
        ("state", "jump_threshold", FLUID_JUMP_THRESHOLD),
        ("jump", "swim_up", WATER_SWIM_UP),
        ("jump", "swim_down", WATER_SWIM_DOWN),
        ("travel", "acceleration", WATER_ACCELERATION),
        ("travel", "drag", WATER_DRAG),
        ("travel", "gravity", WATER_GRAVITY),
    ];
    for (section, key, ours) in exact {
        let theirs = number(&t, section, key).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ours, theirs, "[{section}] {key}");
    }
    let pace = number(&t, "pace", "water").unwrap_or_else(|e| panic!("{e}"));
    assert!(
        (water_pace_factor() - pace).abs() < 0.001,
        "{}",
        water_pace_factor()
    );
}

/// Source water at y 60 to `top`, a floor of full cubes at 59 and under.
fn pool(top: i32) -> impl Fn(i32, i32, i32) -> Option<Fluid> {
    move |_, y, _| {
        (60..=top).contains(&y).then_some(Fluid {
            kind: FluidKind::Water,
            level: 0,
        })
    }
}

fn floor(_: i32, y: i32, _: i32) -> Option<f64> {
    (y <= 59).then_some(1.0)
}

fn jump() -> Controls {
    Controls {
        jump: true,
        ..Controls::default()
    }
}

#[test]
fn jump_held_in_deep_water_swims_up_by_the_jars_rule() {
    // On the floor of a pool 3 deep: the water is over 0.4 up the box, so jump swims up
    // (`jumpInLiquid`), never a ground jump; the tick is vy + 0.04, then drag and gravity.
    let water = pool(62);
    let b = Body {
        pos: [0.5, 60.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    assert!(water_height(&water, b.pos) > FLUID_JUMP_THRESHOLD);
    let b = step(&floor, &water, &b, &jump());
    assert!(b.in_water && b.jump_ticks == 0, "{b:?}");
    let want = WATER_SWIM_UP * WATER_DRAG - WATER_GRAVITY;
    assert_eq!(b.vel[1], want);
    // Held, it rises and stays at the surface: the feet never sink back under the pool's floor
    // line, and the eyes come out.
    let mut b = b;
    let mut out = false;
    for _ in 0..80 {
        b = step(&floor, &water, &b, &jump());
        out |= !b.eye_in_water;
    }
    assert!(out, "{b:?}");
}

#[test]
fn in_water_one_deep_jump_swims_and_thin_water_jumps_from_the_ground() {
    // Source water fills 8/9 of its block: on the floor of 1-deep water the water is 0.888 up
    // the box, over 0.4, so jump swims up (vy + 0.04), no ground jump.
    let water = pool(60);
    let b = Body {
        pos: [0.5, 60.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    let b = step(&floor, &water, &b, &jump());
    assert!(b.vel[1] < JUMP_VELOCITY / 2.0, "{b:?}");
    // Off the ground in the last 0.29 of the water: still a swim up (`!onGround()` comes first).
    let b = Body {
        pos: [0.5, 60.6, 0.5],
        ..Body::default()
    };
    assert!(water_height(&water, b.pos) <= FLUID_JUMP_THRESHOLD);
    let b2 = step(&floor, &water, &b, &jump());
    assert!(b2.vel[1] < JUMP_VELOCITY / 2.0, "{b2:?}");
    // On the ground in thin flowing water (level 6: 2/9 of the block, under 0.4 up the box): a
    // ground jump (`jumpFromGround`), as on land.
    let thin = |_: i32, y: i32, _: i32| {
        (y == 60).then_some(Fluid {
            kind: FluidKind::Water,
            level: 6,
        })
    };
    let b = Body {
        pos: [0.5, 60.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    assert!(water_height(&thin, b.pos) <= FLUID_JUMP_THRESHOLD);
    let b3 = step(&floor, &thin, &b, &jump());
    assert!(b3.in_water && b3.jump_ticks > 0, "{b3:?}");
}

#[test]
fn touching_water_at_all_is_in_water() {
    // Feet 0.2 under the top of a source block (60.689): the 1.12 rule (0.4 up the box) said
    // dry; the jar says in water, and water's drag and acceleration apply.
    let water = pool(60);
    let b = Body {
        pos: [0.5, 60.689, 0.5],
        ..Body::default()
    };
    let b = step(&floor, &water, &b, &Controls::default());
    assert!(b.in_water, "{b:?}");
    let fwd = Controls {
        forward: true,
        ..Controls::default()
    };
    let mut b = Body {
        pos: [0.5, 60.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    for _ in 0..100 {
        b = step(&floor, &water, &b, &fwd);
    }
    let before = b.pos[2];
    let b = step(&floor, &water, &b, &fwd);
    let pace = (b.pos[2] - before) / 0.98;
    let want = WATER_ACCELERATION / (1.0 - WATER_DRAG);
    assert!((pace - want).abs() < 1e-6, "{pace} vs {want}");
}
