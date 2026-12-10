# Shut in a pocket of rock over roofed water (issue 173)

## The wall

Race 48259709703 lane 1 (seed fresh-171868294529933364, #186's reproduce race on main 5518048f) stopped at gear with "no progress in idle" for 24,000 ticks. It is #173's signature. Its stairs down for iron cut into a flooded cave at (126, 44, 401). The water escape then left it standing on the stone cell (125, 44, 403) inside a pocket of air, (125..126, 45..46, 401..403), in the cave's stone roof. The `why` grid (probe 48310903752, tick 30000) shows water from y 42 to 44 under stone at y 45 all round, and no shore anywhere. From 13,380 the planner planned "stairs down" 893 times, and each was refused "Boxed" (water at every heading's first step). Every relocation found no walk off and no swim (`explore_walk`), so normal planning chose the same stairs again.

## Fix

In `explore_walk`, a relocation that finds no walk off, no swim and no sky over the feet (`arrival::sky_over`) cuts stairs up along the turned heading (`Stairs::up`). Noted "relocate: stairs up from …".

## Tests

- `plan/tests/pocket_up.rs`: `a_relocation_shut_in_rock_over_water_cuts_stairs_up` (a pocket two high over a flooded cave, the planner stepped).
- The exact case `cases/173-water-pocket`, cut by `replay case` from rs-l01-b00's recording at 12,000 (mob parity, #316).

## Evidence

- **Exact case** (probe 48376964818). With main's planner: `Stopped { at: 18480, "no progress for 4800 ticks", idle }`, the bot at (125.3, 45.0, 403.5) in the pocket, with 224 boxed stairs. With the fix: `Passed { at: 19000, "alive and moving 6000 ticks past the stop" }`. "relocate: stairs up from (125, 45, 403)" fired once, at 13,580, and the bot climbed out (y 27 at 15,600, y 19 at 16,800). The case's status is now `passes`.
- **The live prewall does not reproduce.** Its snapshot is at 9,600, about 3,800 ticks before the stall, and the bots diverge. Main had 0 of 8 stalls (races 48342419769, 48355343239). The fix arm (48347814233) had 0 of 4 stalls and 0 firings. Lane 6's prewall, another #173 stop of a different shape (explores NoPath at the surface), was 0 of 4 on main (48362801800). So this is Part of #173: Closes needs a live case that reproduces.

## Wall 2: explore legs lost under rock (issue 173, lane 6)

Race 48259709703 lane 6 (rs-l06-b00) stopped at gear with "no progress for 4800 ticks" in explore. The bot sat in its own dug pocket under rock round (182, 70, 286); gravel fell at (184, 76, 290). Stairs up from (184, 76, 290) were StepFailed on all four headings. Then 115 explore legs alternated west (135, 75, 290) and east (229, 68, 285), each routed and then lost NoPath 60 to 80 ticks in. The feet swapped between (181.3, 68, 285.5) and (183.7, 75, 290.5), 8.9 apart, over `STUCK_NEAR` 8, so `explore_stuck` never counted the run, and its remedy was Nether-only anyway (grid probe 48408732316 at 7000).

### Fix

`STUCK_NEAR_OVERWORLD` = 16 and `Stuck::failed_within`; `Plan::unstick_overworld`, called first in `explore_ahead`: stuck with no open sky returns `Stairs::up` along the quarter heading, noted "explore legs stuck under rock: stairs up instead". Tests: `plan/tests/explore_stuck_rock.rs`.

### Evidence

- Exact case `cases/173-surface-explore` (cut from rs-l06-b00 at 5500, checkpoint 4800). Main (probe 48398372354): Stopped at 10960, "no progress for 4800 ticks". Fix (probe 48416109604): `Passed { at: 11920, "alive and moving 6000 ticks past the stop" }`, plan suite green, "stuck under rock" fired 6 times in the ledger. Status is now `passes`.
- Live prewall of lane 6 was 0 of 4 on main (race 48362801800), so this is Part of #173.
