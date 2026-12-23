# The track (manager, Dec 22 2026, after the second audit)

The goal: a bot that wins from spawn on a world it has never seen.
**The aim now: more bots FROM SPAWN at a blaze spawner holding food and armour.** Today about 6 of 84. Target by 10 AM Dec 23: 15 of 84, and 3 or more bots with 7 blaze rods.

## What the audit found (the export of every race, 1,120 from-spawn bots, Dec 18 to 21)
- Flat since Dec 18: portal kit about 78%, in the Nether 37 to 49%, fortress 13 to 18%, spawner 5 to 7%, rods 0 to 0.6%. One sprint swings the Nether share by 10 points on the same code: read three, not one.
- 62% of bots die, 35% stall, 3% run out the clock.
- Where they stop: stone pickaxe or earlier 255; **holding the portal kit, never in the Nether 376 (34%)**; in the Nether before a fortress 294 (piglins 81 of them); at a fortress 122 (wither skeletons 41); at a spawner 67.
- Median ticks: kit at 16,700, Nether at 62,500. **Kit to Nether is 41,000 ticks (34 minutes) and loses 44% of kit holders.** Stalls there: stairs cut into water, trapped in water, no log in reach under ground, a retreat that never ends. Deaths there: zombies, skeleton arrows, suffocation.
- The kit measurement stands (32 food + iron armour: nether > fortress 5 to 10 of 12, spawner > rods 0 to 6 of 12), and from snapshots the gate is ahead at every stage. From spawn it is unproven.

## The rules
1. **Decisions are made from spawn**, and one arm of 84 swings by ten bots on the same code and worlds (Dec 23: 48 and 38). So: the change's own ledger counts first (did it fire, did what it is for happen); then the rate per holder of the stage before; two arms a side (168) before a switch goes ON; a gap under 10 of 84 between single arms is "cannot tell". Snapshot pairs find causes; they do not decide.
2. One item at a time, at the step that loses the most from-spawn bots. Now: **the portal step (kit to Nether)**.
3. Count before building: where the ticks and the bots go, from ledgers and the export, then the biggest slice first.
4. A proven change ON in main the same day; a flat one deleted.
5. Functional rules as before: a pure function over a view, thresholds in config, a ledger note on every new path.

## Who does what
- `lead`: the portal step. A time budget of the 40 bots in `agents/manager/portal-bots.tsv` first, then the biggest slice, proven from spawn with `until=nether`.
- Manager: the gate decision from spawn (two pairs, 168 bots an arm: main against `issue-gate-off`), the piglin count (golden boots as a practice kit), ranked lists from the export after each sprint, merges, runners.

## The gate's rule (fixed before the races)
The gate stays ON if, over both pairs, bots at a spawner are level or better and bots in the Nether are within 5 of 168. If it loses Nether entries the armour row goes off and food stays; if food also loses, the gate goes off.
