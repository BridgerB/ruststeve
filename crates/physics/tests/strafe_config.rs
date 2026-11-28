//! The strafe's constants are config/strafe.toml's (issue 70): the core reads no files, so it
//! mirrors the numbers read from the 26.1.2 client jar (probe 46183736540), and this test holds
//! the two equal, the derived paces included.

use physics::{
    Body, Controls, FORWARD_IMPULSE_MIN, FORWARD_INPUT, INPUT_MIN_SQ, SNEAKING_SPEED, no_fluid,
    step,
};

const CONFIG: &str = include_str!("../../../config/strafe.toml");

fn number(table: &toml::Table, section: &str, key: &str) -> Result<f64, String> {
    let value = table
        .get(section)
        .and_then(|s| s.get(key))
        .ok_or_else(|| format!("config/strafe.toml has no [{section}] {key}"))?;
    value
        .as_float()
        .or_else(|| value.as_integer().map(|i| i as f64))
        .ok_or_else(|| format!("[{section}] {key} is not a number"))
}

fn near(ours: f64, theirs: f64, tolerance: f64, what: &str) -> Result<(), String> {
    if (ours - theirs).abs() <= tolerance {
        Ok(())
    } else {
        Err(format!(
            "{what}: physics {ours}, config/strafe.toml {theirs}"
        ))
    }
}

/// Full cubes at y = 63 and below.
fn ground(_: i32, y: i32, _: i32) -> Option<f64> {
    (y <= 63).then_some(1.0)
}

/// The 201st tick's move of `c` from rest on flat ground, `(dx, dz)` in blocks a second.
fn pace(c: &Controls) -> (f64, f64) {
    let mut b = Body {
        pos: [0.5, 64.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    for _ in 0..200 {
        b = step(&ground, &no_fluid, &b, c);
    }
    let before = b.pos;
    let b = step(&ground, &no_fluid, &b, c);
    ((b.pos[0] - before[0]) * 20.0, (b.pos[2] - before[2]) * 20.0)
}

#[test]
fn the_constants_are_config_strafe_toml() -> Result<(), String> {
    let t: toml::Table = CONFIG
        .parse()
        .map_err(|e| format!("config/strafe.toml: {e}"))?;
    near(
        FORWARD_INPUT,
        number(&t, "input", "input_scale")?,
        0.0,
        "input scale",
    )?;
    near(
        SNEAKING_SPEED,
        number(&t, "input", "sneak_scale")?,
        0.0,
        "sneak scale",
    )?;
    near(
        INPUT_MIN_SQ,
        number(&t, "turn", "input_min_sq")?,
        0.0,
        "input minimum",
    )?;
    near(
        FORWARD_IMPULSE_MIN,
        number(&t, "sprint", "forward_impulse_min")?,
        0.0,
        "forward impulse minimum",
    )?;
    let walk = Controls {
        forward: true,
        ..Controls::default()
    };
    let diagonal = Controls { left: true, ..walk };
    let (_, straight) = pace(&walk);
    near(
        straight,
        number(&t, "derived", "straight_walk")?,
        0.001,
        "straight",
    )?;
    let (dx, dz) = pace(&diagonal);
    near(
        dx.hypot(dz),
        number(&t, "derived", "diagonal_walk")?,
        0.001,
        "diagonal",
    )?;
    near(
        dz,
        number(&t, "derived", "diagonal_walk_axis")?,
        0.001,
        "diagonal axis",
    )?;
    let (sx, _) = pace(&Controls {
        sneak: true,
        ..diagonal
    });
    near(
        sx,
        number(&t, "derived", "diagonal_sneak_axis")?,
        0.001,
        "diagonal sneak",
    )?;
    let (rx, rz) = pace(&Controls {
        sprint: true,
        ..diagonal
    });
    near(
        rx.hypot(rz),
        number(&t, "derived", "diagonal_sprint")?,
        0.001,
        "diagonal sprint",
    )?;
    Ok(())
}
