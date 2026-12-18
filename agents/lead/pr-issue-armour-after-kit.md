A shield and iron armour made after the cast's kit and before the portal, as a goal row behind a route switch. Shipped OFF (`config/route.toml [switch] armour_after_kit = false`); the lean route is unchanged until the switch is turned.

Why: the 5 AM sprint 50291155715 lost 52 of 84 bots to death and none of the 52 had made one piece of armour; 32 died while defending (skeletons and zombies above ground, piglins and blazes in the Nether). The shield the lean route makes on arriving in the Nether almost never gets made: 1 of 26 attempts in race 50310904416 and 0 of 22 in the 9 AM sprint 50340631747 (14 of the 21 failures are a table or furnace place refused beside the portal), so every spawner bot of both fought blazes with no shield.

What changed:
- `config/route.toml`: `armour_after_kit` (compiled as `world::stage::ROUTE_ARMOUR_AFTER_KIT`, like `cast_first`).
- `config/goals.toml`: the row `armour-after-kit`: a shield, then an iron helmet, chestplate and leggings (21 raw iron, coal).
- `config/armour.toml`: `clock_ticks = 12000`, the row's bound; past it the race casts with what it has.
- `plan::armour` (new): the pure `step(view, since, tick, rules) -> Off | Make | Over` with unit tests, and `missing(world)`.
- `Plan::armour_wanted`: picks the row on the lean race once `kit_made` holds and before a portal is lit; notes `armour after kit: begun / made / over`. Three plan fields, all `serde(default)`.

Evidence (switch-on copy `issue-armour-after-kit-on`, never merged):
- Paired practice races from race 50310904416's `iron_kit` snapshots on two fresh worlds (fresh-382133459436844541, fresh-148166670205325862), 8 bots a lane, cap 72,000: ON runs 50385022485 + 50385044202, OFF runs 50385057963 + 50385070821. Shield held 15/16 against 0/16; helmet 13, chestplate 4, leggings 0. Nether reached 7/16 against 7/16, fortress 1 against 1, deaths 5 against 5. The row began 15 times and ended on its clock 14 times; the shield came about 1,000 ticks after the row began in most bots, the helmet 6,000 to 10,000.
- Tests: probe 50383358267 (clippy on plan and world, `cargo test -p plan armour`, the route and keep tests) on bd13dec3.

Against it (read after this PR was opened): the from-spawn race of the first version of the row (helmet, chestplate, leggings, no shield; run 50364813659, the same 6 worlds and 84 bots as the off race 50310904416, cap 288,000) reached the Nether with 27 bots against 41, the fortress with 12 against 19, the spawner with 6 against 7. Of bots whose kit was whole, 48% reached the Nether (27 of 56) against 66% (41 of 62). The row began 49 times, made the full set 12 times and ran out its clock 36 times. So the three iron pieces cost the Nether from spawn, and the practice pair above (16 bots an arm, cap 72,000) was too small to show it. **The switch must stay off with this row.** This PR is still safe to merge because it ships off and changes nothing until the switch is turned; the follow-up trims the row to the shield alone (1 ingot, about 1,000 ticks) and proves that before any switch flip.

Unverified: fewer deaths, and whether a shield-only row keeps Nether entry.
