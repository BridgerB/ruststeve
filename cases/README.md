# Exact cases

Each directory is one bot failure cut from its own recording by `replay case` (brain/ruststeve/design/incident-to-regression.md), run in the lockstep sim by `crates/bot/tests/cases.rs` on every CI run. `status = "fails"` marks a case not yet fixed (the test asserts it still stops, naming its issue); the fixing PR flips it to `"passes"`.
