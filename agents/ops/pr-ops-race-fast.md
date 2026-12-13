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

## Dec 13: runner-minutes per 8-lane race, before and after (director 3:35 AM)

Already in main since #413 (Dec 12 8:05 AM): the `lanes` job builds the race's binaries once a commit and every lane downloads them. Read from each run's job and step times (`gh api runs/<id>/jobs`); "build" = steps named build/compile/cargo, all jobs.

| run | head | runner-min total | build | "Race the lane" | other | build in each lane (s) |
|---|---|---|---|---|---|---|
| 48964631212 | issue-167-lean-gate | 252.6 | 42.0 | 192.1 | 18.5 | 275,282,282,275,360,259,352,290 |
| 48964450627 | issue-218-provision | 420.6 | 45.4 | 352.0 | 23.2 | 360,289,305,298,287,348,288,376 |
| 48957340439 | main 2d920ebd | 270.8 | 45.2 | 206.4 | 19.3 | 292,371,288,388,359,297,283,283 |
| 48949287956 | main 2d920ebd | 361.4 | 43.7 | 295.0 | 22.6 | 273,267,363,372,308,277,303,293 |
| 48949113921 | issue-171-crowd | 146.1 | 43.0 | 85.0 | 18.1 | 377,286,246,291,294,293,381,262 |
| 48936242583 | issue-188-table-floor | 163.0 | 41.4 | 104.5 | 17.1 | 365,293,286,249,220,361,282,274 |
| **after #413** | | | | | | |
| 49094170872 | issue-186-burrow-down | 123.0 | 7.0 | 104.4 | 11.6 | 0 in every lane |
| 49084594261 | issue-fx-gear-wetcut | 500.8 | 5.7 | 477.1 | 18.0 | 0 |
| 49079393471 | issue-167-cast-first | 407.6 | 6.0 | 384.9 | 16.7 | 0 |
| 49069288466 | issue-218-provision | 174.9 | 6.3 | 155.6 | 13.0 | 0 |
| 49069134733 | main 9d36cb05 | 41.4 | 7.2 | 23.6 | 10.6 | 0 |
| 49062069187 | main b71b9f7e | 79.5 | 5.0 | 63.0 | 11.4 | 0 |

Build per 8-lane race: 41-45 runner-min before, 5-7 after (one ~6 min build in the `lanes` job): about 37 runner-min saved per race. Everything around the race step (build + setup + publish) went from 58-69 to 16-25 runner-min. The totals differ by the race step itself (cap and content), not by the build.
