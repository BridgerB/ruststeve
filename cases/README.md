# Exact cases

Each directory is one bot failure cut from its own recording by `replay case` (brain/ruststeve/design/incident-to-regression.md), run in the lockstep sim by `crates/bot/tests/cases.rs` on every CI run. `status = "fails"` marks a case not yet fixed (the test asserts it still stops, naming its issue); the fixing PR flips it to `"passes"`.

`cases/costs.toml` holds each case's seconds in a CI cases job (the `case <name> ... in N s` line of its log). `cases.rs` places the cases on the two CI shards by it, longest first to the lighter shard; a new case counts the median until its seconds are added there. The numbers judge nothing, they only balance the shards.
