//! The night's number (fx-eyes, Dec 12): the End kit's hut and row pause and the way home's hut
//! are once a night, on every night of a run. `World::day_time` is the time of day, so the
//! `day_time / 24_000` they had was 0 on every night and they fired on the first night only.

use plan::home::{NIGHT_UNTIL, night_now, night_of};
use world::World;

fn at(total_ticks: i64) -> World {
    let mut w = World::new();
    w.day_clock = Some(world::DayClock {
        total_ticks,
        game_time: 0,
        rate: 1.0,
    });
    w
}

/// Two nights of one run have two numbers, and each keeps its own from the dusk's guard through
/// midnight to the morning after.
#[test]
fn two_nights_have_two_numbers_and_each_keeps_its_own_across_midnight() {
    // The first night: the dusk's guard (11,342), dusk, just before and after midnight, dawn.
    let first = [
        11_342,
        12_542,
        23_999,
        24_000,
        24_100,
        23_460 + 500,
        24_000 + 5_999,
    ];
    for t in first {
        assert_eq!(night_now(&at(t)), 0, "tick {t}");
        // What the sites had: the same 0, but on the second night too.
        assert_eq!(at(t).day_time().unwrap_or(0) / 24_000, 0, "tick {t}");
    }
    // The second night: the same moments a day on.
    let second = [35_342, 36_542, 47_999, 48_000, 48_100, 48_000 + 5_999];
    for t in second {
        assert_eq!(night_now(&at(t)), 1, "tick {t}");
        assert_eq!(at(t).day_time().unwrap_or(0) / 24_000, 0, "tick {t}");
    }
    // The number turns at noon, never between the dusk's guard and the morning.
    assert_eq!(night_now(&at(24_000 + NIGHT_UNTIL)), 1);
    assert_eq!(night_of(1, NIGHT_UNTIL - 1), 0);
    assert_eq!(night_of(1, NIGHT_UNTIL), 1);
    // No clock yet: the first night's number.
    assert_eq!(night_now(&World::new()), 0);
}
