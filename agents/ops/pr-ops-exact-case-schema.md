Part of #314: the insight-store outage (director, Dec 10 8:45 PM).

Every race's `insight / publish` job has failed since Dec 9 with `Found field 'exact_case', but no such field exists for table 'run'`: #314 writes `exact_case` into run rows, but `schema/insight-v1.surql` (SCHEMAFULL `run`) never defined it. No race since reached the store or the dashboard export.

Fix: `DEFINE FIELD IF NOT EXISTS exact_case ON run TYPE option<string>` beside `pre_wall` and `stuck_snap`. ingest executes the schema on every open, so the published store takes the field by re-definition; no migration. Absent values are stripped before the write (`absent_nulls`), so option<string> is enough.

Proof: ingest.yml publish dispatched on this branch, run 48705874551, green. `insight-latest` assets moved from Dec 9 13:21 to Dec 11 03:54 UTC (dashboard.json.zst 801 KB, insight.surrealkv.tar.zst 695 MB, insight-seen-v5.txt), so the Road and Trends site rebuilds from a fresh export.
