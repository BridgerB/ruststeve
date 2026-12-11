Part of #312

A Nether tunnel could cut stairs down into the lava sea. The router only priced a step under y 40; a route that gained a block of the way by going down took it. #312's lane 1 (race 48608062956) cut six stairs from y 41 to the door at (-279, 31, 41) in 60 ticks, the cut opened into a lava lake the bot had not seen, and it burned from 20 hp to 1.5.

Fix: in the Nether, `tunnel::route_keeping` refuses a step down into feet under `LAVA_FLOOR_Y` 33 from a cell at or over it, counted in `Route.lava_refused` and written in the "tunnel route" note ("N steps down into the lava sea (under y 33) refused"). Docs: wall 32 in `docs/problems/fortress-search.md`. Test: `a_nether_tunnel_stops_over_the_lava_sea_and_counts_its_refusals` (crates/plan/tests/lava_floor.rs).

Evidence, exact prewall cases, 8 lanes of 1 bot, cap 15,600. This branch is on top of the hoglin change (`issue-nether-hog`, Part of #312, ready earlier), so the arms include it:
- #312's case: main 48512471783 7/8 dead; hoglin change alone 48534027414 6/8; this branch (3beed538) race 48619941033 4/8 dead (piglin melee 3, a hoglin's knock into lava 1) and 4 at the cap; the refusal note fired 24 times in 6 of 8 lanes.
- #328's case: race 48619965445, 0 deaths, 8 at the cap, 0 firings, 10 to 36 tunnel routes a lane as before (no stall).

"Part of": no bot is shown past the stop yet; piglin packs still kill 3 of 8 on #312's case.


## Second world (director 2026-12-10 4:43 PM)

Another seed, `far-fortress` (snapshot-nether lane 2 of race 48185698354, the Nether stage; not an exact resume: an exact resume of a stage snapshot exits at 0 s, race 48675231999), 8 lanes of 1 bot, cap 15,600, same commit pair. Before (main, race 48676891328): 1/8 dead (lava, a piglin's knock), 7 at the cap. After (this branch with the hoglin and lava-floor changes, race 48676906796): 2/8 dead (both magma cube), 6 at the cap. None of the deaths is a hoglin, piglin-melee or lava-sea death in the after arm; the signatures this PR targets did not occur in this world, so it shows no regression of them and no gain (the world has none to remove). The two magma-cube deaths are a different path (n=8, noise-level). Stages reached are the same (stairs and explore caps).


### Exact second world (far-fortress, rs-l00-b00's own prewall snapshot of race 48676891328)

Paired 8 lanes of 1 bot, exact, cap 15,600, seed far-fortress. Before (main, race 48700799035): 4/8 dead (piglin arrow 2, piglin spear 1, lava after a ghast 1), 4 at the cap. After (this branch, race 48700811118): 6/8 dead (piglin arrow 3, piglin melee 3), 2 at the cap. No hoglin death in either arm and no lava-sea death in the after arm, so the two signatures this PR targets are absent here and it shows no gain in this world. The after arm has more piglin deaths (6 against 3); at n=8 that is within noise, but it is not evidence for the PR either, and piglins remain the dominant killer in both worlds.
