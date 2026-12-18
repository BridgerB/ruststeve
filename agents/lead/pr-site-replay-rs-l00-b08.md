The replay page's bot is now sprint 50291155715's biggest failure (Dec 18 5 AM, main 6443bd3, 6 worlds x 14, cap 288,000): rs-l00-b08, badlands, lane 0, one of 7 bots with the signature "Bot stops at nether: no progress in idle", the sprint's top signature before the Nether.

What it shows: the bot holds its iron kit at 76:50 deep in a cave and needs only water. From 78:38 every stair up toward the bank of a pool at (209, 63, 2) is boxed at (205, 40, 8): no floor on any side. 667 Boxed stairs, 136 ladder walks and 59 relocations later it ends alive at full health, no progress for 24,000 ticks.

- `site/static/replay-data/rs-l00-b08/`: `view.json.gz.bin` (the view binary on lead-replay-view, probe 50345165153, from `race-50291155715-lane-0/rs-l00-b08.rsr`), `tasks.json` (from its ledger), `meta.json` (the story and jumps, written from the case file).
- `site/src/routes/replay/+page.ts`: the page opens on rs-l00-b08 (rs-l00-b12 stays reachable with `?bot=rs-l00-b12`).
- `site/src/routes/+page.svelte`: the home page's link text.

Unverified: the page is not built here; the PR's own CI builds the site.
