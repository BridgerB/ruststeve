Part of #0 (the 24-hour push, item 2: race lanes stop compiling).

What changed
- race.yml: the `lanes` job builds the release binaries of xtask, bot, results, replay and rcon once and keeps them in a cache keyed by the commit (`race-bin-v1-<sha>`). Every lane, `publish` and `relay` restore them and compile nothing; a later race of the same commit builds nothing at all.
- `publish` cuts the exact cases four at a time instead of one after the other.
- `insight` runs whenever `publish` succeeded. Before, one lane that lost a bot to the harness failed the run and the insight job was skipped (race 48815558272, the Dec 11 scoreboard: published, never ingested by its own run).
- ingest.yml keeps the ingest binary by commit too.

Before (race 48815558272, the Dec 11 scoreboard on main): lane 0 build 361 s; publish 107 s artifacts + 73 s compiling results + 791 s publish step (replay build and cases one by one); insight 82 s building ingest (race 48913752077).

After: EVIDENCE PENDING (proof race request #381 on this branch; a second race of the same commit for the cache hit).

Unverified until those runs: the YAML itself (no actionlint on the cloud box), and the cache's size per commit.
