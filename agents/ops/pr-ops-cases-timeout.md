Part of #0 (CI: a slow exact case no longer cuts a green head at the cases timeout).

What changed
- crates/bot/tests/cases.rs: a shard's cases run side by side, a thread each, and each prints its seconds. A shard takes as long as its slowest case, not their sum.
- ci.yml: the `cases` job's timeout goes from 50 to 75 minutes.

Why: case 188-table-dig alone took 12 minutes in CI 48944096625 and 37 in main's green 48962071269 (41.5 for shard 0, behind 172-water-ladder), and CI 459, 461 and 48970618948 were cut at 50 minutes with every other job green, each costing an 8-job re-run.

What it does not fix: why 188-table-dig takes 12 to 37 minutes (and whether it can hang) is the case's own question (fx-ready). If one case alone runs past 75 minutes the job is still cut.

Evidence: the same cases.rs ran in CI 48944096625 (shard 0: 172-water-ladder 129 s and 188-table-dig 745 s side by side, the job 13 minutes against 31). EVIDENCE PENDING: a green run of this head (CI request #504).
