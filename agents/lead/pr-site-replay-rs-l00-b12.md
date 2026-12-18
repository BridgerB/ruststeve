The replay page now opens the biggest failure of sprint 50241337631 (Dec 18, main 6443bd3, cap 288,000, 8 worlds x 14 bots).

## What changed

- `site/static/replay-data/rs-l00-b12`: rs-l00-b12 on badlands. It held its kit at 14:05, walked 99 blocks to a surface lava pool, failed its one cast there (the pour, 110 ops in: no walk to the stand and no way to dig one), and from 26:24 was boxed in beside the pool: 382 "stairs down" refused for lava beside the step, six relocations with no path, until "no progress" ended it at 45:39, alive at full health.
- It is the summary's own example of the sprint's most common ending: "no progress in idle" before the Nether, 12 bots on all 8 worlds. Getting into the Nether lost 35 of the 85 bots that held the kit (nether 50/112, fortress 23, spawner 7, rods 0).
- `view.json.gz.bin` from replay's `view` binary (probe 50281686081, on branch lead-replay-view), gzipped; `tasks.json` from the bot's ledger; `meta.json` written by hand.
- The replay page opens it by default and the main page's "Watch one stuck bot" text says so. The earlier replay stays at `?bot=rs-l00-b01`.

## Evidence

- Sprint release: race-50241337631, case rs-l00-b12 (NoProgress 24,000 ticks in idle).
- CI on the head 3fc220db: run 50283318176, green.

## Unverified

- Not looked at in a browser: the page code is unchanged, the data has the same shape as rs-l00-b01's (tasks/log, palette/track/frames).
