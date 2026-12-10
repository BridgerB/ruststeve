# A rest that cannot heal (issue 218, rods_7 stop)

## The wall

Race 48458820163 (main f6229131, #218's prewall case resumed exact, 8 lanes of 1 bot): 7 of 8 bots ended "cap in defend" at the spawner, task idle, health 4.58, food 17, 4,700 to 12,000 ticks without progress (a lane killed by a blaze made the eighth). Lane 1's ledger from the resume (139,200) shows: no food of any kind in the pack, no pickaxe, 61 cobbled deepslate. Health does not regenerate under food 18 (`eat::HEALS_FROM`), and nothing held raises the food bar, so the sealed rest (wall 26, `sealed_rest_step`) was walled in and `take_cover` rested 769 times to the cap. Above the danger line the planner already goes on from such a rest ("no rest: nothing to heal with"); at or under it (8.0) it hid for good.

## Fix

`Plan::starved_since` and `STARVED_REST_TICKS` (2,400): a rest that cannot heal is bounded; once it has lasted that long, even at the danger line, `take_cover` returns `None` and the bot goes on, noted "no rest: a rest that heals nothing is over". The bound restarts when the bot can heal or is no longer hurt, and never applies while burning.

## Tests

- `plan/tests/fortress_search.rs`: `a_rest_that_cannot_heal_is_over_after_its_bound`.
- The exact case `cases/218-starved-rest`, cut by `replay case` from rs-l01-b00's recording at 139,400 (race 48458820163).
