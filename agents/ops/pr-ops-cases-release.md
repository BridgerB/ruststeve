Part of #0 (CI under 20 minutes: the exact cases run in a release build).

What changed
- ci.yml `cases` job: `cargo nextest run --release`, like worlds and walk. The cases were the only sim work in CI built unoptimized.
- The `cases` timeout comes back down from 75 to 30 minutes.
- brain: ci-on-runners says so.

Before (main CI 49029956116 on 88de4de1, 14 cases, unoptimized): the two cases shards took 27.6 and 33.2 minutes and the whole run 34; every other job is 15.4 minutes or less. In shard 1: 187-idle 1,925 s, 395-nether-entry-b13 1,121 s, 218-rods-idle 775 s, 342-stairs-underground 482 s, 343-idle-boxed-falling 432 s, 172-water-ladder 288 s, 173-water-pocket 200 s.

After, measured in a probe (49033737408 on 88de4de1, shard 1/2, release, one runner, no compile cache): build 348 s, then the shard in 184 s: 187-idle 183 s, 395-nether-entry-b13 142 s, 218-rods-idle 94 s, 342-stairs-underground 63 s, 343-idle-boxed-falling 54 s, 172-water-ladder 43 s, 173-water-pocket 24 s. Every case ended with the same outcome at the same tick as in the unoptimized run (same stop tick, same reason, same ticks run).

EVIDENCE PENDING: a green CI of this head, 9897fb84 (request #619): both shards' minutes and the whole run's.

Unverified until then: shard 0 in release (168-arrow-skeleton, 1,588 s unoptimized, is in it), and the build time with CI's compile cache.
