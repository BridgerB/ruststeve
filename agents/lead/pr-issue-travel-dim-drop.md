refactor(plan): delete the travel-target-by-dimension switch

Part of #535

## What changed

The `travel_target_by_dimension` switch and its code are deleted: the line in `config/route.toml`, `world::stage::ROUTE_TRAVEL_BY_DIMENSION`, `plan::tunnel::target_held`, the `Travel.dimension` field, the drop of a target set in another dimension in the fortress search, and `crates/plan/tests/travel.rs`. The switch was off in main, so main's behaviour does not change.

## Why

Raced from spawn to the fortress on six worlds, 84 bots an arm, it was worse: Nether 48, fortress 11, spawner 1 with it on (race 51261813576) against Nether 37, fortress 15 on main (race 51254940677). Of the bots that entered the Nether 23% found a fortress against 41%. Flat or worse code does not stay.

## Evidence

- The two races above.
- CI on the head d3c5467d: run 51312239060, green.

## Not verified

- A moment written while the field existed carries a `dimension` key in its travel state; the struct takes unknown keys (`#[serde(default)]`, no `deny_unknown_fields`), which CI's replay cases exercise.
