//! Climbing's constants are config/climb.toml's (issue 72): the core reads no files, so it mirrors
//! the numbers read from the 26.1.2 client jar (probes 46823358099 and 46899754293), and this test
//! holds the two equal and checks the climb's rules on a hand-built ladder.

use physics::{
    Body, CLIMB_CLAMP, CLIMB_SPEED, Climb, Controls, Facing, LADDER_DEPTH, Surface, no_fluid,
    step_on,
};

const CONFIG: &str = include_str!("../../../config/climb.toml");

fn number(section: &str, key: &str) -> f64 {
    let t: toml::Table = toml::from_str(CONFIG).unwrap_or_else(|e| panic!("climb.toml: {e}"));
    t.get(section)
        .and_then(|s| s.get(key))
        .and_then(|v| v.as_float())
        .unwrap_or_else(|| panic!("config/climb.toml has no [{section}] {key}"))
}

#[test]
fn the_constants_are_config_climb_toml() {
    assert_eq!(CLIMB_CLAMP, number("climb", "clamp"));
    assert_eq!(CLIMB_SPEED, number("climb", "speed"));
    assert_eq!(LADDER_DEPTH, number("ladder", "depth"));
    let t: toml::Table = toml::from_str(CONFIG).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<&str> = t["tag"]["blocks"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    assert_eq!(names.len(), 9);
    for n in names {
        assert_ne!(Climb::of(n, Some("north")), Climb::None, "{n}");
    }
    assert_eq!(Climb::of("stone", None), Climb::None);
    assert_eq!(
        Climb::of("ladder", Some("east")),
        Climb::Ladder(Facing::East)
    );
}

/// Stone at y 63 and below, and a wall of stone at z 1 from y 64 up; a ladder facing north on
/// it in the cells (0, 64..=73, 0), its box at z 13/16 to 1.
fn solid(_: i32, y: i32, z: i32) -> Option<f64> {
    (y <= 63 || z == 1).then_some(1.0)
}

fn surface(x: i32, y: i32, z: i32) -> Surface {
    if x == 0 && z == 0 && (64..=73).contains(&y) {
        Surface {
            climb: Climb::Ladder(Facing::North),
            ..Surface::PLAIN
        }
    } else {
        Surface::PLAIN
    }
}

fn run(b: Body, c: &Controls, ticks: usize) -> Body {
    (0..ticks).fold(b, |b, _| step_on(&solid, &no_fluid, &surface, &b, c))
}

#[test]
fn a_ladder_is_climbed_held_and_slid_down() {
    let start = Body {
        pos: [0.5, 64.0, 0.5],
        on_ground: true,
        ..Body::default()
    };
    // Forward into the ladder (south, yaw 0): the body stops on its thin box, not the cell's
    // edge, and climbs.
    let up = Controls {
        forward: true,
        yaw: 0.0,
        ..Controls::default()
    };
    let b = run(start, &up, 40);
    assert!(
        (b.pos[2] - (1.0 - LADDER_DEPTH - 0.3)).abs() < 1e-6,
        "against the ladder's box: {b:?}"
    );
    assert!(b.pos[1] > 67.0, "climbed: {b:?}");
    assert_eq!(b.fall_distance, 0.0);
    // Jump alone climbs too.
    let jump = Controls {
        jump: true,
        ..Controls::default()
    };
    let j = run(start, &jump, 40);
    assert!(j.pos[1] > 67.0, "jump climbs: {j:?}");
    // Let go, sneaking: held on the rung.
    let hold = Controls {
        sneak: true,
        ..Controls::default()
    };
    let h = run(b, &hold, 20);
    assert!((h.pos[1] - b.pos[1]).abs() < 0.2, "held: {b:?} -> {h:?}");
    // Let go: it slides down at no more than 0.15 a tick and lands unhurt.
    let mut d = b;
    for _ in 0..200 {
        let next = step_on(&solid, &no_fluid, &surface, &d, &Controls::default());
        assert!(
            d.pos[1] - next.pos[1] <= CLIMB_CLAMP + 1e-9,
            "{d:?} -> {next:?}"
        );
        d = next;
    }
    assert!(
        d.on_ground && d.pos[1] == 64.0 && d.fall_distance == 0.0,
        "{d:?}"
    );
}
