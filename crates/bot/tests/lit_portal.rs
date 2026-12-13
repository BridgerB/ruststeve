//! fx-gear (#312, docs/problems/nether-entry-descent.md wall 3): cast-first's AFTER race
//! 49079393471 lit portals at y -54 in l0 (39,120) and l3 (41,680), and both bots left them for
//! the nether kit's wood and never came back. The two cases here are cut from those bots'
//! recordings mid-cast (l0 at 38,400, l3 at 40,800; `replay case`, probe 49094720054) and run in
//! the lockstep sim from the recorded plan: the cast ends, the kit's step is a trip, and with a
//! stone pickaxe of `spare_uses` held the kit is waived and the portal walked into. The sim has
//! no portal transfer, so "entered" is the plan's "enter the portal at", after the waiver.
//! They live out of `cases/`: their `[expect]` cannot pass a Nether stage in the sim.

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
        .join("tests/lit_portal")
        .join(name);
    let case = bot::case::Case::read(&dir).unwrap();
    let ran = bot::case::run(&case, &table, goal_items());
    let keep = |l: &&String| {
        l.contains("portal lit")
            || l.contains("nether kit")
            || l.contains("enter the portal")
            || l.contains("nether entry")
    };
    for l in ran.ledger.iter().filter(keep) {
        println!("{name}: {l}");
    }
    println!("{name}: {:?} after {} ticks", ran.outcome, ran.ticks);
    ran.ledger
}

fn first(ledger: &[String], what: &str) -> Option<usize> {
    ledger.iter().position(|l| l.contains(what))
}

fn waived_then_entered(name: &str) {
    let ledger = run_case(name);
    let lit = first(&ledger, "portal lit");
    let waived = first(&ledger, "nether kit waived at a lit portal");
    let entered = first(&ledger, "enter the portal at");
    assert!(lit.is_some(), "{name}: the cast did not light");
    assert!(waived.is_some(), "{name}: the kit was not waived");
    assert!(entered.is_some(), "{name}: no walk into the portal");
    assert!(waived < entered, "{name}: entered before the waiver");
}

#[test]
fn l0_lit_portal_is_entered_with_what_is_held() {
    waived_then_entered("312-lit-portal-l0");
}

#[test]
fn l3_lit_portal_is_entered_with_what_is_held() {
    waived_then_entered("312-lit-portal-l3");
}
