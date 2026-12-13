//! #218 (wall 36 of fortress-search): the stock run. Short of `nether_food` on the first arrival
//! in the Nether, unhurt, before the fortress stage and with its portal near, the bot goes back
//! through to stock; once a race, never when hurt, never past the fortress, never from far.

use std::sync::Arc;

use plan::stock_run::{DAY_LEFT, NEAR, looks_on, wanted};
use plan::{Aim, Plan};

/// Ticks to dusk at day time 965, the morning of race 48964450627 lane 1's arrival.
const DAY: i64 = 11_577;

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn notes(p: &Plan, what: &str) -> usize {
    p.events.iter().filter(|e| e.what.starts_with(what)).count()
}

#[test]
fn a_run_is_wanted_only_short_unhurt_before_the_fortress_and_once() {
    // Race 48949287956 lane 0: in the Nether at 0 points, health 20.
    assert!(wanted(0, 72, Some(20.0), 8.0, false, false));
    // The floor held: no run.
    assert!(!wanted(72, 72, Some(20.0), 8.0, false, false));
    // At or under the danger line: wall 24's walk, never.
    assert!(!wanted(0, 72, Some(8.0), 8.0, false, false));
    // Past the fortress stage: on with the rods.
    assert!(!wanted(0, 72, Some(20.0), 8.0, true, false));
    // A run made: never again.
    assert!(!wanted(0, 72, Some(20.0), 8.0, false, true));
    // No floor set: no run.
    assert!(!wanted(0, 0, Some(20.0), 8.0, false, false));
}

#[test]
fn the_run_begins_at_a_near_portal_and_is_once_a_race() {
    let mut p = Plan::with_table(Aim::Race, goal_table());
    let portal = (10, 40, 10);
    assert!(p.stock_run_begin(0, Some(20.0), false, Some((portal, 3)), DAY, 100));
    assert_eq!(p.stock_run.since, Some(100));
    assert_eq!(p.stock_run.portal, Some(portal));
    assert_eq!(p.stock_run.begun, 1);
    assert_eq!(notes(&p, "stock run: back through the portal at"), 1);
    // The run's end makes it the race's one run.
    p.stock_run_end(500, "back in the Nether", String::new());
    assert!(p.stock_run.done);
    assert!(p.stock_run.since.is_none());
    assert!(!p.stock_run_begin(0, Some(20.0), false, Some((portal, 3)), DAY, 600));
    assert_eq!(p.stock_run.begun, 1);
}

#[test]
fn a_far_or_unknown_portal_ends_the_run_before_it_begins() {
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(!p.stock_run_begin(0, Some(20.0), false, Some(((0, 40, 0), NEAR + 1)), DAY, 100));
    assert!(p.stock_run.done);
    assert_eq!(notes(&p, "stock run: not begun, the portal is far"), 1);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(!p.stock_run_begin(0, Some(20.0), false, None, DAY, 100));
    assert!(p.stock_run.done);
    assert_eq!(notes(&p, "stock run: not begun, no portal on record"), 1);
}

#[test]
fn a_bot_that_needs_no_run_writes_nothing_and_may_run_later() {
    let table = goal_table();
    let floor = table.survival.nether_food;
    let mut p = Plan::with_table(Aim::Race, table);
    // Fed, then hurt: no run, no note, and the one run is not spent.
    assert!(!p.stock_run_begin(floor, Some(20.0), false, Some(((0, 40, 0), 2)), DAY, 100));
    assert!(!p.stock_run_begin(0, Some(4.0), false, Some(((0, 40, 0), 2)), DAY, 120));
    assert!(p.events.is_empty());
    assert!(!p.stock_run.done);
    assert!(p.stock_run_begin(0, Some(20.0), false, Some(((0, 40, 0), 2)), DAY, 140));
}

#[test]
fn the_overworld_look_goes_on_only_while_the_gate_holds_and_dusk_is_far() {
    assert!(looks_on(true, false));
    assert!(!looks_on(true, true), "dusk near: back, no night outside");
    assert!(!looks_on(false, false), "the gate over: back");
}

/// Race 49063425400: every bot arrived at night, went through, met "dusk near" at once and came
/// back with nothing. Too little daylight left: no run, noted, and the race's one run is spent.
#[test]
fn a_run_is_never_begun_with_too_little_daylight_left() {
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(!p.stock_run_begin(0, Some(9.0), false, Some(((13, 38, 5), 0)), 0, 40));
    assert!(p.stock_run.done);
    assert_eq!(notes(&p, "stock run: not begun, too late in the day"), 1);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(!p.stock_run_begin(
        0,
        Some(20.0),
        false,
        Some(((13, 38, 5), 0)),
        DAY_LEFT - 1,
        40
    ));
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(p.stock_run_begin(0, Some(20.0), false, Some(((13, 38, 5), 0)), DAY_LEFT, 40));
}
