# Exact cases

Each directory is one bot failure cut from its own recording by `replay case` (brain/ruststeve/design/incident-to-regression.md), run in the lockstep sim by `crates/bot/tests/cases.rs` on every CI run. `status = "fails"` marks a case not yet fixed (the test asserts it still stops, naming its issue); the fixing PR flips it to `"passes"`.

`cases/costs.toml` holds each case's CPU seconds (its time run alone, `CASE=<name>` in a probe). `cases.rs` splits the cases over the two CI shards by it so the slowest shard's run is short (the runner's 4 cores shared among a shard's cases); a new case counts the median until its seconds are added there. The numbers judge nothing, they only place cases on shards.
