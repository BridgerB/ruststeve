Part of #0 (the 24-hour push, item 2: race lanes stop compiling).

What changed
- race.yml: the `lanes` job builds the release binaries of xtask, bot, results, replay and rcon once and keeps them in a cache keyed by the commit (`race-bin-v1-<sha>`). Every lane, `publish` and `relay` restore them and compile nothing; a later race of the same commit builds nothing at all.
- `publish` cuts the exact cases four at a time instead of one after the other.
- `insight` runs whenever `publish` succeeded. Before, one lane that lost a bot to the harness failed the run and the insight job was skipped (race 48815558272, the Dec 11 scoreboard: published, never ingested by its own run).
- ingest.yml keeps the ingest binary by commit too.

Before (race 48815558272, the Dec 11 scoreboard on main): lane 0 build 361 s; publish 107 s artifacts + 73 s compiling results + 791 s publish step (replay build and cases one by one); insight 82 s building ingest (race 48913752077).

After, cold (race 48955711077 on ce28170a, 2 lanes x 2 bots, cap 6000, green): `lanes` built the binaries once in 364 s; each lane compiled nothing (16 to 21 s from checkout to the race step, against 361 s); `publish` took 18 s whole and compiled nothing (a 4-bot race, so no measure of the case cutting); `insight` ran and built ingest in 79 s (first build of the commit).

CI: 48982338469 green on 420f3dfd (ce28170a plus a merge of main only; the proof race above ran ce28170a).

Unverified: a second race of one commit building nothing at all (request #427 is still queued and will run 420f3dfd), the cache size per commit, and the four-at-a-time case cutting on a full race (the proof race had 4 bots).
