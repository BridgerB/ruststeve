//! The dashboard export (brain/ruststeve/design/tracker.md): the rows steve's /road and /trends
//! read, out of the store into one small JSON file, so hal downloads a few MB per store swap
//! instead of the 2.2 GB store. The store stays the truth; this is a view of it, rebuilt on
//! every store upload by the same ingest job.
//!
//! JSON because steve reads it with `JSON.parse` and no native addon; columnar (field names
//! once, then a row of values per record) because the keys of ~10^5 legs were most of its bytes.
//! The job compresses it with zstd; hal unpacks it.

use serde_json::{Map, Value, json};

/// The export's own version: steve refuses a file whose version it does not know.
pub const VERSION: u32 = 1;

/// `leg_try`'s fields steve reads (its `LegRow`), in this order.
pub const LEG_FIELDS: &[&str] = &[
    "race_run",
    "bot",
    "commit",
    "seed",
    "stage",
    "from_rank",
    "reached",
    "tick",
    "leg_ticks",
    "ending",
    "killer",
    "doing",
    "why",
    "at",
    "on_main",
    "real",
    "scoreboard",
];

/// `run`'s fields steve reads (its `RunRow`), in this order.
pub const RUN_FIELDS: &[&str] = &[
    "race_run",
    "bot",
    "commit",
    "seed",
    "at",
    "on_main",
    "real",
    "scoreboard",
    "ending",
    "killer",
    "stage_reached",
    "from_rank",
];

/// The SurrealQL each table is read with: the same rows steve's store reader selected.
pub fn select(fields: &[&str], table: &str, filter: &str) -> String {
    format!("SELECT {} FROM {table}{filter}", fields.join(", "))
}

pub const RUN_FILTER: &str = " WHERE counted = true AND from_rank != NONE";

/// Rows as `{fields, rows}`: each row's values in the fields' order, an absent field (NONE) as
/// null.
pub fn columns(fields: &[&str], rows: &[Value]) -> Value {
    let rows: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Array(
                fields
                    .iter()
                    .map(|f| r.get(*f).cloned().unwrap_or(Value::Null))
                    .collect(),
            )
        })
        .collect();
    json!({ "fields": fields, "rows": rows })
}

/// The whole export: its version, the store's stamp (whatever names the store it came from),
/// the legs and the runs.
pub fn export(store: &str, legs: &[Value], runs: &[Value]) -> Value {
    let mut m = Map::new();
    m.insert("version".to_owned(), json!(VERSION));
    m.insert("store".to_owned(), json!(store));
    m.insert("legs".to_owned(), columns(LEG_FIELDS, legs));
    m.insert("runs".to_owned(), columns(RUN_FIELDS, runs));
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_become_columns_with_absent_fields_as_null() {
        let rows = vec![
            json!({"race_run": "1", "bot": "b00", "tick": 540, "at": "2026-12-05T00:00:00Z", "real": true}),
            json!({"race_run": "1", "bot": "b01", "real": false}),
        ];
        let c = columns(&["race_run", "bot", "tick", "at", "real"], &rows);
        assert_eq!(
            c,
            json!({
                "fields": ["race_run", "bot", "tick", "at", "real"],
                "rows": [
                    ["1", "b00", 540, "2026-12-05T00:00:00Z", true],
                    ["1", "b01", null, null, false],
                ],
            })
        );
    }

    #[test]
    fn the_selects_read_what_steve_read() {
        assert_eq!(
            select(RUN_FIELDS, "run", RUN_FILTER),
            "SELECT race_run, bot, commit, seed, at, on_main, real, scoreboard, ending, killer, stage_reached, from_rank FROM run WHERE counted = true AND from_rank != NONE"
        );
        assert_eq!(
            select(LEG_FIELDS, "leg_try", ""),
            "SELECT race_run, bot, commit, seed, stage, from_rank, reached, tick, leg_ticks, ending, killer, doing, why, at, on_main, real, scoreboard FROM leg_try"
        );
    }

    #[test]
    fn the_export_carries_its_version_and_store() {
        let e = export("s1", &[], &[]);
        assert_eq!(e["version"], json!(VERSION));
        assert_eq!(e["store"], json!("s1"));
        assert_eq!(e["legs"]["rows"], json!([]));
        assert_eq!(
            e["runs"]["fields"].as_array().map(Vec::len),
            Some(RUN_FIELDS.len())
        );
    }
}
