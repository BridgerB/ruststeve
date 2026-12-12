//! #218 (wall 35 of fortress-search): the provision gate holds the second stocking on the
//! surface while the safe food held is under `nether_food`, for `GATE_CLOCKS` clocks at most;
//! failed walks move the look on instead of ending it; every path writes a counted note.

use std::sync::Arc;

use plan::{ANIMAL_EMPTY_LEGS, ANIMAL_MOVES, Aim, GATE_CLOCKS, GATE_MOVES, Plan};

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
