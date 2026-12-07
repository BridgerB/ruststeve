# Shut in under rock with no log: the wait (bot-failure #174)

The signature is "Bot stops at log: no progress in idle" (#174): 5 bots, all on `badlands`, in the wide race 47626280828 (main d0f47a39, from spawn, `goal=race`, cap 72,000). No snapshot before the wall was kept, so the judge is the issue's reproduce command: badlands from spawn, before (this race's lane 3) against after.

## Needs
- A bot that sees no log and has no explore leg with a way, under rock, gets out to where logs are seen: up to the open sky, by stairs, by hand when nothing is held.
- On the surface the choice waits as before (a treeless place is the explore's problem, not a dig).
- The climb writes its own reason on every stair note, so its firings are counted.

## Risks
- Digging stone by hand is slow (about 150 ticks a block); still far less than the 24,000 ticks of waiting that end the run.
- The climb toward a target 24 up and 24 along could come out under water or lava: `dig_toward`'s stairs keep their own refusals, a target three cuts come no nearer to is refused, and after `SURFACE_TRIES` (8) the choice waits as before.

## Done (world terms)
On badlands from spawn, fewer bots end `no-progress` at `in_world`/`log` than the race's 5 of 14, the shut-in bots reach a log, and the stair notes with the reason "no log and no explore with a way under rock: up to the open sky" are counted.

## The last recorded failure (race 47626280828, lane 3, badlands)
- **What happened**: rs-l03-b04, b09 and b12 stood at the feet cell (-19, 37, 22) on stone from tick 300 to the end (24,140, 24,800 and 34,860), with nothing held; b00 and b11 the same at (-6, 58, 9) and (5, 58, -4) on terracotta. rs-l03-b04's ledger: two explores (`explore to (39, 44, 8) failed: NoProgress`, `explore to (-19, 42, 66) failed: NoPath`), then 424 "wait (no candidate had a way; look again shortly)" and 33 "relocate (n of 6) (12 choices in a row had no way)", nothing else, until `NoProgress { for_ticks: 24000, task: "idle" }`.
- **Cause (structural)**: `Plan::choose` (the wood choice) has three ways out: a walk to a log in view, stairs to a log seen over the feet (`stairs_to_log`), and an explore leg with a route. Shut in a cave with no log seen, none applies, and its fallback is a wait counted toward a relocation, which is another explore with no route. No path in the wood choice digs, so a bare bot under rock never leaves.

### The fix (this branch)
- `Plan::wood_climb`, called by `choose` after the explore: under rock (`world::stage::open_sky` false), `stairs_to_surface_for` with the reason `WOOD_CLIMB_WHY` ("no log and no explore with a way under rock: up to the open sky"); on the surface, `None` and the wait as before.
- Test: `shut_in_under_rock_with_no_log_the_wood_choice_climbs_to_the_sky` (crates/plan/tests/iron_search.rs): in a carved cell under stone the choice cuts stairs up with that reason; under the open sky it does not.

### The judge so far (race 47646224722 on e73d57f9, badlands lane 1)
- No bot spawned in the cave this time (the server spreads spawns at random: the 14 first cells were all on the surface, y 65 to 77), and none ended `no-progress` at `in_world` (5 before). That is the spawn, not the fix, and is not counted as evidence.
- The climb fired for one bot, rs-l01-b04: 7 notes "stairs up toward the surface … (no log and no explore with a way under rock: up to the open sky)" from tick 23,320 to 47,320, under rock after its first stone pickaxe (13,620).

### Unverified
- The shut-in spawn itself: no snapshot of it was kept (a race before triage). #174 stays open until a race from a snapshot in that cave, or a spawn there, shows the climb out.
