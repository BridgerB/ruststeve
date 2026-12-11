## fix: walks keep clear of where arrows hit the bot (Part of #175)

Case: the #175 exact prewall (wreck-treasure, rs-l04-b08 of race 48256229448). On main 7/8 bots die on the walk to a surface log (arrow 3, creeper 3, witch 1); with the shun fix (creepers) 6/8, arrow deaths 4/8. Reading the four arrow deaths per lane (races 48642698224 lanes 0 and 2, 48648969534 lanes 0 and 3): all in one cave band under the plains (y 33 to 46, once y -8) that every walk to a log crosses, with 2 to 5 skeletons in it, 20 to 0 health in 300 to 450 ticks.

What the bot remembers (runtime only, no coordinate): the feet cell where each arrow from a bow shooter (skeleton, stray, bogged) hit it (`Plan::learn_shots`, crates/plan/src/shot.rs). A new hit within 5 blocks of a remembered cell renews it; at most 16 cells; a cell is forgotten 6000 ticks (5 game minutes) after its last arrow. Walks (`Walk::more.shot`) shun every remembered cell by 10 blocks (`Cells::shunning`), except a cell the feet are inside (a bot in the band must still have a way out; the existing `SHUN_FREE` also frees the first 6 blocks). With no cell remembered a walk's route is what it was. When a walk finds no way round, the existing paths take over (area refused, then the stairs up through rock). Ledger note on each new cell: "shot here: a route keeps 10 blocks from ...".

Unit tests (crates/bot/tests/shot_band.rs): an arrow from a skeleton is remembered once, renewed, forgotten past its memory, a zombie's blow is not an arrow; an empty band gives the same route (waypoints, cost) as the plain cells; a band is not shunned from inside it; a route around a band keeps off it.

### Evidence

- Exact #175 case, 8 bots (races 48696881597 and 48701071871, issue-175-shot cf6aa82a): deaths 2/8 (arrow 1, zombie 1), cap 6/8, gear 8/8, "shot here" fired 12 times in 4 of 8 bots. Main: 7/8 deaths (arrow 3, creeper 3, witch 1). Shun branch: 6/8 (arrow 4).
- Passing case, the #237 badlands table snapshot, 8 bots (races 48713062174 and 48737783635): stone_pickaxe 7/8, gear 4/8, deaths 2/8 (inWall 1, arrow 1), firings 2. Main on the same snapshot (races 48591633626 and 48665907124): stone_pickaxe 6/8, gear 3/8. No drop in passing stages; the path fired twice, so it changes almost nothing where no one shoots the bot.
- CI: run 48731792927, green, on head e866d22f (main merged; docs-only head 96799ac9, CI 48831834026 green).

### Not shown (so Part of, not Closes)

- The exact sim case (`replay case` from a failing bot's recording) flipping fails to passes in CI is not done; the live prewall is the second check only.
- One world for the #175 case; two arrow/zombie deaths remain (the cover flicker at under 13 health, step (2), is not built).
