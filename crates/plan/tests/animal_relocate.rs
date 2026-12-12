//! #218 (wall 34): the stocking's look for animals moves to another region after
//! `ANIMAL_EMPTY_LEGS` legs that gained no food, a counted "animals: relocate" note, and not
//! before; a leg that gained food begins the count again.

use std::sync::Arc;

use plan::{ANIMAL_EMPTY_LEGS, ANIMAL_MOVES, Aim, Plan};

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

#[test]
fn ten_empty_legs_make_a_relocation_due_and_food_found_begins_the_count_again() {
    let mut p = Plan::with_table(Aim::Race, goal_table());
    // Nine legs with nothing: not yet.
    for _ in 0..ANIMAL_EMPTY_LEGS - 1 {
        assert!(!p.animal_leg(0));
    }
    // A leg that gained food: the count begins again.
    assert!(!p.animal_leg(8));
    for _ in 0..ANIMAL_EMPTY_LEGS - 1 {
        assert!(!p.animal_leg(8));
    }
    // The tenth empty leg since: due.
    assert!(p.animal_leg(8));
    // Food found while hops are going ends them.
    p.animal_hops = 2;
    assert!(!p.animal_leg(16));
    assert_eq!(p.animal_hops, 0);
    // At most ANIMAL_MOVES relocations a run.
    p.animal_moves = ANIMAL_MOVES;
    for _ in 0..ANIMAL_EMPTY_LEGS {
        assert!(!p.animal_leg(16));
    }
}
