//! fx-gear (#312, docs/problems/nether-entry-descent.md wall 5): race 49101723529's l5 cast 8 times
//! at (68, -54, -136) from 43,720 and lit none; a skeleton behind a wall cut each try by a defend
//! after 600 ticks, and three ends read "- (-)". The case here is cut from its recording just
//! before the first try (43,200, the recorded plan nearest 43,700; `replay case`, probe 49181791299) and run in the lockstep sim from the recorded
//! plan: every cast's end line says where the cast stood (`cast::Cast::cut_text`).
//! It lives out of `cases/`: its `[expect]` is the race's, not this wall's.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

fn goal_items() -> BTreeMap<String, i32> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let goals: plan::make::Goals = toml::from_str(&text).unwrap();
    bot::progress::goal_items(&goals)
}

fn run_case(name: &str) -> Vec<String> {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/cast_cut")
        .join(name);
    let case = bot::case::Case::read(&dir).unwrap();
    let ran = bot::case::run(&case, &table, goal_items());
    let keep = |l: &&String| {
        l.contains(" cast:")
            || l.contains(" cast after")
            || l.contains("cast state")
            || l.contains("defend Skeleton")
            || l.contains("no way to")
            || l.contains("sight dig held")
            || l.contains("own water")
            || l.contains("toward the bank")
            || l.contains("portal lit")
    };
    // Every line from the own-water op on (46,500 to 47,800), where the race's bot left for a
    // bank; the rest by `keep`.
    let tick = |l: &String| -> u64 {
        l.split_whitespace()
            .next()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0)
    };
    for l in ran
        .ledger
        .iter()
        .filter(|l| keep(l) || (46_500..=47_800).contains(&tick(l)))
    {
        println!("{name}: {l}");
    }
    println!("{name}: {:?} after {} ticks", ran.outcome, ran.ticks);
    ran.ledger
}

#[test]
fn l5_every_cast_end_says_where_it_stood() {
    let ledger = run_case("312-cast-cut-l5");
    let ends: Vec<&String> = ledger
        .iter()
        .filter(|l| l.contains("end") && l.contains(" cast after"))
        .collect();
    assert!(!ends.is_empty(), "no cast ended");
    for e in &ends {
        assert!(
            e.contains("cast state: "),
            "a cast end without its state: {e}"
        );
    }
}

/// Wall 5's fix under its guard (director, Dec 13 6:55 PM, (a)): cut at op 204 (the scoop of its
/// own water) under the skeleton's fire, the resume is held, noted; the counts of both notes are
/// printed (the resume may still fire once the shooter has been quiet 600 ticks).
#[test]
fn l5_holds_the_own_water_resume_under_fire() {
    let ledger = run_case("312-cast-cut-l5");
    let count = |what: &str| ledger.iter().filter(|l| l.contains(what)).count();
    let held = count("cast resume for its own water held");
    let resumed = count("cast resumed for its own water");
    println!("312-cast-cut-l5: own-water resume held {held}, resumed {resumed}");
    assert!(held >= 1, "the own-water guard did not hold under fire");
}
