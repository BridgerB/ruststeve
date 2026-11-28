//! Issue 76: a run's bow shots reach the case file, kills by kind, so arrows per blaze kill can
//! be pooled over races.

use data::EntityKind;
use plan::volley::VolleyState;
use results::VolleyCounts;

#[test]
fn a_run_that_shot_nothing_has_no_volley_row() {
    assert_eq!(VolleyCounts::of(&VolleyState::default()), None);
}

#[test]
fn kills_go_by_kind_with_their_arrows() {
    let v = VolleyState {
        shots: 9,
        hits: 5,
        misses: 3,
        unseen: 1,
        kills: 3,
        kill_arrows: 8,
        by_kind: vec![
            (EntityKind::Blaze, 2, 5),
            (EntityKind::Skeleton, 1, 3),
            (EntityKind::Ghast, 1, 2),
        ],
        dodges: 2,
        ..VolleyState::default()
    };
    let c = VolleyCounts::of(&v).expect("a row");
    assert_eq!((c.shots, c.hits, c.misses, c.unseen), (9, 5, 3, 1));
    assert_eq!(c.arrows_per_kill("blaze"), Some(2.5));
    assert_eq!(c.arrows_per_kill("skeleton"), Some(3.0));
    assert_eq!(c.arrows_per_kill("ghast"), Some(2.0));
    assert_eq!(c.dodges, 2);
    assert_eq!(c.arrows_per_kill("stray"), None);
}
