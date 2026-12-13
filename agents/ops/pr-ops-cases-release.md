Part of #0 (CI under 20 minutes: the exact cases run in a release build).

What changed
- ci.yml `cases` job: `cargo nextest run --release`, like worlds and walk. The cases were the only sim work in CI built unoptimized.
- The `cases` timeout comes back down from 75 to 30 minutes.
- brain: ci-on-runners says so.

Before (main CI 49029956116 on 88de4de1, 14 cases, unoptimized): the two cases shards took 27.6 and 33.2 minutes and the whole run 34; every other job is 15.4 minutes or less. In shard 1: 187-idle 1,925 s, 395-nether-entry-b13 1,121 s, 218-rods-idle 775 s, 342-stairs-underground 482 s, 343-idle-boxed-falling 432 s, 172-water-ladder 288 s, 173-water-pocket 200 s.

After, measured in a probe (49033737408 on 88de4de1, shard 1/2, release, one runner, no compile cache): build 348 s, then the shard in 184 s: 187-idle 183 s, 395-nether-entry-b13 142 s, 218-rods-idle 94 s, 342-stairs-underground 63 s, 343-idle-boxed-falling 54 s, 172-water-ladder 43 s, 173-water-pocket 24 s. Every case ended with the same outcome at the same tick as in the unoptimized run (same stop tick, same reason, same ticks run).

After, CI 49039781096 on this head 9897fb84 (GREEN): the whole run 17.1 minutes (was 34). cases(0) 7.7 min and cases(1) 8.2 (were 27.6 and 33.2), each a 4.5-minute release build then about 3.5 minutes of cases. The slowest job is now test partition 2 at 16.3; worlds 9.1, walk 10.0 and 10.5, test 10.9 and 9.5, lint 2.1.

Shard 0 in release: 168-arrow-skeleton 141 s (was 1,588), 186-escape-noprogress 165 s (1,147), 395-nether-entry-b07 144 s (911), 342-stairs-lane7 50 s (368), 188-table-dig 35 s (284), 173-surface-explore 19 s (152), 342-stairs-up 14 s (123). Shard 1 as in the probe (187-idle 201 s, the slowest case).

All 14 cases ended with the same outcome, at the same tick, after the same number of ticks as in the unoptimized main CI 49029956116: the release build changes the time, not the result.

CI under 20 minutes (the 24-hour push, item 3): MET on this run, 17.1 minutes on a loaded fleet, with 3 minutes of margin; the next limit is test partition 2 (16.3).
