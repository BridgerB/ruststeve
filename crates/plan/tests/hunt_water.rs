//! A hunt the water escape cuts is begun again on the same animal (arm D's run 51085590677
//! rs-l02-b00: "hunt Pig 1616" 119 times, to the no-progress stop). `hunt::water_cut` counts the
//! cuts in a row of one animal and says when it is refused.

use plan::hunt::water_cut;

#[test]
fn the_third_cut_in_a_row_of_one_animal_refuses_it() {
    let (a, refused) = water_cut(None, 1616, 3);
    assert_eq!((a, refused), ((1616, 1), false));
    let (b, refused) = water_cut(Some(a), 1616, 3);
    assert_eq!((b, refused), ((1616, 2), false));
    let (c, refused) = water_cut(Some(b), 1616, 3);
    assert_eq!((c, refused), ((1616, 3), true));
}

#[test]
fn another_animal_starts_the_count_again() {
    let (a, _) = water_cut(Some((1616, 2)), 742, 3);
    assert_eq!(a, (742, 1));
}

#[test]
fn zero_never_refuses_and_the_file_has_it_on() {
    assert!(!water_cut(Some((1616, 500)), 1616, 0).1);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = plan::make::Table::new(&goals).unwrap();
    assert!(table.survival.hunt_water_cuts > 0);
}
