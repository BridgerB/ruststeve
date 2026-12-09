//! `verify --plan` compares a stepped plan with a plan checkpoint as the checkpoint carries it
//! (`record::as_recorded`), and names the fields that differ (`plan_check::differing_fields`).

use plan::{Aim, Plan, TaskRecord};
use replay::plan_check::differing_fields;

#[test]
fn a_plan_as_recorded_loses_only_its_skipped_fields() {
    let mut plan = Plan::new(Aim::Race);
    plan.records.push(TaskRecord::Note {
        at: 1,
        what: "a note".to_owned(),
        why: "the ledger's, per tick".to_owned(),
    });
    let recorded = record::as_recorded(&plan).unwrap();
    assert!(recorded.records.is_empty(), "records are serde(skip)");
    let names: Vec<String> = differing_fields(&plan, &recorded)
        .into_iter()
        .map(|d| d.0)
        .collect();
    assert_eq!(names, vec!["records".to_owned()]);
    // Twice through is the same plan: nothing else is lost on the way.
    assert_eq!(record::as_recorded(&recorded).unwrap(), recorded);
}

#[test]
fn differing_fields_names_each_field_with_both_values() {
    let a = Plan::new(Aim::Race);
    let mut b = a.clone();
    assert!(differing_fields(&a, &b).is_empty());
    b.retry_at = 31_071;
    b.walks = 56;
    let diffs = differing_fields(&a, &b);
    let names: Vec<&str> = diffs.iter().map(|d| d.0.as_str()).collect();
    assert_eq!(names, vec!["walks", "retry_at"]);
    assert!(diffs[1].1.contains("retry_at: 0"), "{}", diffs[1].1);
    assert!(diffs[1].2.contains("retry_at: 31071"), "{}", diffs[1].2);
}
