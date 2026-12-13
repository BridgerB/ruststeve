
## fix: an arrow that landed proves the line past a partial block (Part of #168)

rs-l06-b11 of sprint 48968079296 stood at its furnace in a smelt's collect and eat loop until it died to one skeleton's arrows. 6 of 11 arrows landed, a shield was in the off hand, and no defend under fire ever began. A new ledger note, "arrows land, no shooter named" (`defend::fire_unanswered`, at most once in 200 ticks), says what the check sees when that happens. On the case it read: every hit is an arrow whose cause is the skeleton; Skeleton 19861 is 9.2 off, 5 under the feet, in range; "seen by the check: false, its line to the eye stops at ((661, 0, -122), PointedDripstone)".

Cause: `cover::entry` stops a sight line at any cell whose collision is not empty, and a partial block (a pointed dripstone, a fence) has a height in the data and no footprint. The skeleton shoots past the thin column, the check calls the bot unseen, `under_fire` names nobody, and the task in hand goes on under the arrows.

Change: `under_fire` already needs a bow shooter's hit within 200 ticks; with that hit, it reads the shooter's line with `cover::seen_body_thin` (only full blocks stop it). The under-fire retreat judges its own cell and searches cover the same way (`cover::cover_cells_thin`), so it does not end "in cover" behind the block the arrows pass. Every other caller keeps the plain check. When the shooter named is one the plain check does not see, the ledger says "under fire past a thin block: <kind> <id>" with the run's count (`Plan::fire_thin`). Tests in `crates/plan/tests/under_fire.rs`: the note says what the check sees; a shooter past a pointed dripstone whose arrow landed is under fire. docs/problems/under-fire.md wall 8 and the brain note combat-and-pacing are updated.

### Evidence

- cases/168-arrow-shielded, before (probe 49021461860, the note alone): stops as the bot did, health 15.3, 8.8, 5.5, dead in the smelt; the note fired three times with the dripstone named.
- after (probe 49022281539, the fix with the case's branch merged in a scratch branch): "Passed, alive and moving 6000 ticks past the stop" at 85,240. "under fire past a thin block" 4 times by tick 70,291 (the read was cut at 70,940), each followed by "defend Skeleton 19861 (under fire)", a retreat, "in cover" and a fire hold ended "healed" after 28 to 112 ticks.
- plan tests: probe 49023302998 on 78028bb6, all green, the new dripstone test among them; brain-check 0.
- on the real head (probe 49052891237, issue-168-unseen e99ecc70 = main 338bfbea merged, with main's arrow model): Passed at 75,400, alive and moving 6000 ticks past the stop; "under fire past a thin block" 16 times, 16 defends under fire, 13 fire holds, each ended "healed". The case's status is set to "passes" on this branch (c1f8269e).
- cases/168-arrow-bamboo (rs-l05-b02 of sprint 48983295016, stop 42,440; still stops on main b71b9f7e, CI 49063595856) gets past on this branch: CI 49064948630 on c410f6aa went red only because it now passes, so its status is set to "passes" (d8839e93). Probe 49068474216: Passed at 48,440; "under fire past a thin block" 6 times (5 in the first 80 ticks), 7 defends under fire, 2 fire holds. Health went 16, 12, 7, 3, and the bot then explored and cut stairs at 3 health for 20,000 ticks without healing: it lives, but on a thin margin, and a bot that walks on at 3 health is its own wall.
- CI: run 49080962802, green on head d8839e93 (main 338bfbea merged). The run before it (49064948630 on c410f6aa) was red only because cases/168-arrow-bamboo got past while its file said fails.

### Not shown

- Part of #168, not Closes: the live 8x1 pair on the bamboo prewall (rs-l05-b02) is still to run, and cases/168-arrow-stairs still stops.

- Not counted on a real server: no race has run on this branch. The firings above are from the sim on one case.
- The case is not a reproduced stop in the strict sense: in the sim its bot dies 760 ticks earlier than the recorded bot did, so the case sits outside the k of n of reproduced stops. Its flip is evidence that the sight rule was the reason no defend began; it is not a replay of the recorded death turned around.
- A limit that stays: after each hold the bot walks back to the same furnace and is shot there again (17.0 health each round in the part read). It lives on the cover, the meal and the shield's blocks; the skeleton is not killed and the furnace is not left. That is the next wall on #168.
- One world, one bot, one skeleton below the bot past one dripstone. Other partial blocks (fences, walls, slabs) take the same path in the code and have no case.
