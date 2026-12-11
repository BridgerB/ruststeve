Part of #312

A fortress bot fought a hoglin because its health (12.6) was over `danger_health` 8, a line sized for two zombie hits. A hoglin hits for about 5 and runs down a retreat: lane 1 took 4.3 and 5.1 in two hits and died chased; lane 6 was among three hoglins at 6.8 and died after 320 ticks of routed retreat.

Fix: `hoglin` joins `never_fight` in `config/goals.toml`, so the defend backs away from it within `flee_radius` with the creeper's machinery and never trades blows. The ledger counts it ("defend turned to Hoglin N at D from <kind> M: a never-fought foe within 8.0"). Docs: wall 31 in `docs/problems/fortress-search.md`. Test: `a_hoglin_is_never_fought` (crates/plan/tests/foe.rs).

Evidence, #312's exact prewall case (race 48222665856 `rs-l00-b07`), 8 lanes of 1 bot, cap 15,600:
- BEFORE main 4f3b89be, race 48512471783: 7/8 deaths, hoglin 2 (lanes 1, 6), piglin arrow 2, piglin melee 2, piglin spear 1; hit by a hoglin in 3 lanes.
- AFTER 691f4469, race 48534027414: hoglin deaths 0/8, no lane hit by a hoglin; the turn-to-Hoglin note fired 92 times in lanes 0 and 3; total deaths 6/8 (piglin arrow 2, piglin melee 3, lava 1), 2 at the cap.

Not fixed here: the piglin deaths (other signatures), and lanes 0 and 3 flipped between a pressing piglin and a near hoglin (75 and 17 turn notes), which may cost them against the piglin. The branch head b15df047 merges main; CI is the gate.

The hoglin signature of #312 is fixed (2/8 deaths to 0/8, 92 firings); no bot is shown getting past the stop yet, since 6 of 8 still die to piglins and lava, so this is "Part of #312". The piglin deaths on the same case are next.


## Second world (director 2026-12-10 4:43 PM)

Another seed, `far-fortress` (snapshot-nether lane 2 of race 48185698354, the Nether stage; not an exact resume: an exact resume of a stage snapshot exits at 0 s, race 48675231999), 8 lanes of 1 bot, cap 15,600, same commit pair. Before (main, race 48676891328): 1/8 dead (lava, a piglin's knock), 7 at the cap. After (this branch with the hoglin and lava-floor changes, race 48676906796): 2/8 dead (both magma cube), 6 at the cap. None of the deaths is a hoglin, piglin-melee or lava-sea death in the after arm; the signatures this PR targets did not occur in this world, so it shows no regression of them and no gain (the world has none to remove). The two magma-cube deaths are a different path (n=8, noise-level). Stages reached are the same (stairs and explore caps).


### Exact second world (far-fortress, rs-l00-b00's own prewall snapshot of race 48676891328)

Paired 8 lanes of 1 bot, exact, cap 15,600, seed far-fortress. Before (main, race 48700799035): 4/8 dead (piglin arrow 2, piglin spear 1, lava after a ghast 1), 4 at the cap. After (this branch, race 48700811118): 6/8 dead (piglin arrow 3, piglin melee 3), 2 at the cap. No hoglin death in either arm and no lava-sea death in the after arm, so the two signatures this PR targets are absent here and it shows no gain in this world. The after arm has more piglin deaths (6 against 3); at n=8 that is within noise, but it is not evidence for the PR either, and piglins remain the dominant killer in both worlds.
