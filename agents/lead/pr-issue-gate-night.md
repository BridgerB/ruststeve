fix(plan): the portal gate's food row waits no night

Part of #535

## What changed

The gate's food row no longer waits a night out. `config/portal_gate.toml` food row `no_night_wait = true` (`portal_gate::night_wait_off`, read by `waits_night`): at dusk with nothing to cook the row ends with "portal gate: food over (...; dusk, and the row waits no night: down without the rest)" and the descent begins, where the dark costs nothing. With false the wait is as before (`night_min_y`). The gate itself is off by default since #545 (`config/route.toml` `portal_gate = false`), so this changes nothing in a race until the gate is switched on again: it is the food row's rule for that day.

## Why

The director's item of Dec 22 1:00 PM: from spawn on the same six worlds, 84 bots an arm, the gate-on arm (main a41e6c44, run 51135876665) had 20 bots idle for 2,000 ticks or more against 9 with the gate off (run 51138046838), most standing on the surface at full health.

Read at about 95,000 ticks from all 84 ledgers of the gate-on arm: 12 bots wrote "portal gate: food waits the night" and stood 2,880 to 12,020 ticks each, about 109,000 idle ticks in all, at y 62 to 73 with the kit whole. 6 of the 12 waited with 0 of 32 pieces after 2,763 to 9,489 ticks of looking. Of the 5 rows that had ended by the reading, three ended on the clock with the 0 of 32 they waited with (rs-l01-b01, rs-l01-b03, rs-l01-b09), one with the 31 it had at dusk (rs-l03-b05), and one met 32 from 8 (rs-l05-b09).

## Evidence

- Probe run 51156415950 on d811aae5: clippy on plan and world, the plan tests (the rule's test is `a_night_is_waited_under_the_sky_or_under_cover_near_the_surface` in portal_gate.rs: with the switch a row waits nowhere, the file has it on for food), brain-check: success.
- Full CI on the head 356b1bba (d811aae5 with main b2b0f1eb merged in): run 51183789855, success.

## Not verified

- No race has run with the switch on; the count of "dusk, and the row waits no night" endings and of "portal gate: food waits the night" (expected 0) in the next from-spawn race is the evidence.
- A row that begins near dusk now ends at once with what the bot holds (pair race 50958237018's rs-l02-b00 did so with 5 of 32 before the wait existed). The pieces held at the Nether's door may fall; the race's count says by how much.
- This is one of the causes of the gate-on arm's idle bots, not all of them: at the gear stage that arm has 170,000 more idle ticks than the gate-off arm, nights waited by the wood gather after the armour row's mining wore the pickaxes down with no wood held. That is not changed here (docs/problems/portal-gate.md has the count).
