//! #218 (wall 35 of fortress-search): the provision gate holds the second stocking on the
//! surface while the safe food held is under `nether_food`, for `GATE_CLOCKS` clocks at most;
//! failed walks move the look on instead of ending it; every path writes a counted note.

use std::sync::Arc;

use plan::{
    ANIMAL_EMPTY_LEGS, ANIMAL_MOVES, Aim, GATE_CLOCKS, GATE_MOVES, Plan, gate_night, night_of,
    stock_waits_night,
};

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn notes(p: &Plan, what: &str) -> usize {
    p.events.iter().filter(|e| e.what == what).count()
}

#[test]
fn short_of_the_floor_the_gate_holds_and_the_floor_met_ends_it() {
    let table = goal_table();
    let floor = table.survival.nether_food;
    let clock = table.survival.provision_ticks;
    assert!(floor > 0, "config/goals.toml sets nether_food");
    let mut p = Plan::with_table(Aim::Race, table);
    // Seed cold's lane 0 (race 48903529519): 6 food points when the look ended.
    assert!(p.provision_gate(6, floor, clock, 1_000));
    assert!(p.provision_gate(6, floor, clock, 1_020));
    assert_eq!(notes(&p, "provisions: held on the surface"), 1);
    // Past the look's own clock the gate still holds.
    assert!(p.provision_gate(30, floor, clock, 1_000 + clock + 20));
    // The floor met: over, noted once, and never held again this run.
    assert!(!p.provision_gate(floor, floor, clock, 9_000));
    assert!(!p.provision_gate(0, floor, clock, 9_020));
    assert_eq!(notes(&p, "provisions: the floor met"), 1);
    assert_eq!(notes(&p, "provisions: the gate given up"), 0);
}

#[test]
fn a_bot_with_the_floor_held_is_never_gated_and_writes_nothing() {
    let table = goal_table();
    let floor = table.survival.nether_food;
    let clock = table.survival.provision_ticks;
    let mut p = Plan::with_table(Aim::Race, table);
    assert!(!p.provision_gate(floor + 8, floor, clock, 100));
    assert!(!p.provision_gate(0, 0, clock, 120), "no floor set: no gate");
    assert!(p.events.is_empty());
}

#[test]
fn the_gate_is_given_up_after_its_clocks_and_the_descent_goes_on() {
    let table = goal_table();
    let floor = table.survival.nether_food;
    let clock = table.survival.provision_ticks;
    let mut p = Plan::with_table(Aim::Race, table);
    assert!(p.provision_gate(0, floor, clock, 500));
    assert!(p.provision_gate(0, floor, clock, 500 + clock * GATE_CLOCKS - 20));
    assert!(!p.provision_gate(0, floor, clock, 500 + clock * GATE_CLOCKS));
    assert!(!p.provision_gate(0, floor, clock, 500 + clock * GATE_CLOCKS + 20));
    assert_eq!(notes(&p, "provisions: the gate given up"), 1);
}

/// One evening has one number (fx-eyes' read, Dec 12): the wait begins when dusk is near, at day
/// time 11,342 (`DUSK_MARGIN` 1,200 before dusk at 12,542), and runs past 12,000, past midnight
/// and to the dawn after. A number that turned at 12,000 made the gate forget the night it was
/// waiting.
#[test]
fn one_evening_from_dusk_near_to_the_next_dawn_is_one_night() {
    let begun = night_of(3, 11_342);
    let mut waited = None;
    // (day count, time of day): dusk near, just under and over 12,000, dusk, late evening,
    // midnight turned, the small hours, dawn, the morning after up to noon.
    for (count, time) in [
        (3, 11_342),
        (3, 11_999),
        (3, 12_000),
        (3, 12_100),
        (3, 12_542),
        (3, 18_000),
        (3, 23_999),
        (4, 0),
        (4, 1_000),
        (4, 5_999),
    ] {
        let night = night_of(count, time);
        assert_eq!(night, begun, "day {count} at {time}");
        // With the gate held the night waited is kept all evening and night.
        waited = gate_night(waited.or(Some(night)), night, true);
        assert_eq!(waited, Some(begun), "day {count} at {time}");
    }
    // The noon after begins the next night's number.
    assert_eq!(night_of(4, 6_000), begun + 1);
    assert_eq!(night_of(4, 11_342), begun + 1);
}

/// Two nights of one run (fx-ready's read, Dec 12: the day was read from the time of day and
/// was always 0). Day 3's dusk, past its midnight, then day 4's dusk: the first night keeps one
/// number across midnight; the second is waited only while the gate holds.
#[test]
fn over_two_nights_the_second_is_waited_only_while_the_gate_holds() {
    let (pieces, stock) = (0, 30);
    // The first night: dusk on day 3, nothing waited yet.
    let first = night_of(3, 13_000);
    assert_eq!(first, 3);
    assert!(stock_waits_night(true, pieces, stock, false, None, first));
    let waited = Some(first);
    // Past midnight the day's number turns; the night's does not, and the wait holds to dawn.
    let late = night_of(4, 2_000);
    assert_eq!(late, first);
    assert_eq!(gate_night(waited, late, true), waited);
    assert!(stock_waits_night(true, pieces, stock, false, waited, late));
    // The second night, dusk on day 4. No gate: one night a run.
    let second = night_of(4, 13_000);
    assert_eq!(second, 4);
    assert_eq!(gate_night(waited, second, false), waited);
    assert!(!stock_waits_night(
        true,
        pieces,
        stock,
        false,
        gate_night(waited, second, false),
        second
    ));
    // The gate held: the first night is forgotten and the second is waited too.
    assert_eq!(gate_night(waited, second, true), None);
    assert!(stock_waits_night(
        true,
        pieces,
        stock,
        false,
        gate_night(waited, second, true),
        second
    ));
}

#[test]
fn failed_walks_move_the_look_on_while_the_gate_holds() {
    let table = goal_table();
    let floor = table.survival.nether_food;
    let clock = table.survival.provision_ticks;
    let mut p = Plan::with_table(Aim::Race, table);
    assert!(p.provision_gate(0, floor, clock, 100));
    // The relocations of the plain look are spent (seed cold: both by tick 6,560).
    p.animal_moves = ANIMAL_MOVES;
    p.failed_in_row = 6;
    assert!(p.gate_turn(120));
    assert_eq!(p.failed_in_row, 0);
    assert_eq!(p.animal_empty, ANIMAL_EMPTY_LEGS);
    // The next leg of the look is a relocation, past ANIMAL_MOVES while the gate holds.
    assert!(p.animal_leg(0));
    assert_eq!(notes(&p, "provisions: the look moves on"), 1);
    // With every relocation made the gate is given up instead.
    p.animal_moves = GATE_MOVES;
    assert!(!p.gate_turn(140));
    assert!(p.gate_over);
    assert!(!p.provision_gate(0, floor, clock, 160));
    assert_eq!(notes(&p, "provisions: the gate given up"), 1);
}
