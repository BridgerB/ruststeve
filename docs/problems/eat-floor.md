# The pack eaten away at the spawner (issue 218, rods_7 stop)

## The wall

Race 48222665856 lane 0 (rs-l00-b03) reached the blaze spawner at 20 health, food 20, holding 5 cooked porkchops and 3 cooked mutton, then ate all eight meals between 132,880 and 136,320, at food 19 and 20 (`eat::eat_to_heal`: a rich meal is taken at any bar under 20 while hurt, for its saturation), between fireballs. At 137,080 it was at 7.2 health with no food left; at 4.58 it was shut in a sealed rest at food 17, where health does not come back (under 18) and nothing in the pack could raise the bar (race 48458820163, 7 of 8 idle for the whole cap). The stall is the end of that spent pack, not the rest. A bounded rest only walks the bot to its death (race 48466602577, 8 of 8 killed).

## Fix

`heal_eat_floor` (goals.toml, 24 points, three cooked porkchops): a meal taken only for saturation (food bar 18 or over, which already heals) leaves at least the floor in the pack. The last meals stay for a bar under 18, where a meal is a need. Noted "meal kept: the last food is for a bar under 18" (`eat::floor_holds`).

## Tests

`plan/tests/eat_floor.rs`.

## Before the portal (director 2026-12-10 4:13 AM, pick B)

Bots enter the Nether with the pack they have, and meals eaten for saturation on the way (food 18 or over, hurt) spend it: lanes 4 and 5 of race 48507379181 went in with 12 points, lane 0 of race 48222665856 with 58 and none left by the spawner. `eat::heal_floor`: in the overworld before any blaze rod is held, the floor is `portal_food` (36) instead of `heal_eat_floor` (24). The clock (`provision_ticks`) is not changed: where no animal lives, hunting on buys nothing (race 48433277383: 0 points after 6,140 ticks). Test: `before_the_portal_the_floor_is_the_portal_food`.
