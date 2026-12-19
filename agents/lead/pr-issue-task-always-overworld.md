The "a task is always chosen" ladder (#490) gets a data row for where it is asked: the overworld only. The switch stays off (`enabled = false`), so nothing changes for a bot on main.

What changed:
- `config/always.toml`: a `dimensions` row (`["minecraft:overworld"]`; empty is everywhere).
- `plan::always::in_dimension`, a pure check with a unit test (`the_ladder_is_asked_only_in_its_listed_dimensions`); `Plan::always_gate` asks it before the ladder is due.

Why the overworld only: with the ladder on everywhere (race 50356737363, 84 bots, against sprint 50340631747 on the same 6 worlds) the run to the Nether got better (iron kits 68 against 61, Nether 44 against 40) and the Nether itself worse (fortress 15 against 20, spawner 5 against 9, deaths 57 against 47; seven Nether bots forgot their planner 18 to 50 times each). All 12 stuck cases the ladder was built on are overworld cases.

Evidence (all with the switch on, on a copy branch):
- Paired practice races, the ladder on in the overworld only, from race 50310904416's `iron_kit` snapshots on two fresh worlds, 8 bots a lane, cap 72,000: ON runs 50400253438 + 50400265327, OFF runs 50385057963 + 50385070821. Nether 11/16 against 7/16, fortress 1 against 1, spawner 1 against 1. The ladder fired 0 times after a bot entered the Nether.
- CI: run 50420533327 green on 4e3a13e3.

Why the switch is not turned on here: CI run 50416011411 on the default-on head was red with 12 behaviour failures. Six were the ladder asked under the `hold` aim (it dug a shaft where the bot idles on purpose); six are under `race` and still open (a dusk with no shelter, a bot that stays by its bed, the home trip's end, a water pit's notch, the iron search in `no_xray`, and case 173-water-pocket stopping again). The flip waits on those.

Unverified: a from-spawn race with the overworld-only row on.
