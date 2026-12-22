chore(config): the portal gate off by default

Part of #535

## What changed

`config/route.toml` `[switch]` `portal_gate = false`, with the reason beside it. The gate's rows (`config/portal_gate.toml`), their code and their tests stay, and the tests that need the gate on set it themselves. Three expectations follow the switch: the gate's own test of the default now says off, and cases `168-arrow-three` and `186-escape-noprogress` are `fails` again, as they were before the gate went on (it had moved the bot away from the recorded death and the recorded stall; it had not answered either). The brain note `food-and-hunting` says when it was on and why it is off.

## Why

The director's decision of Dec 22 1:10 PM. From spawn on the same six worlds, 84 bots an arm, cap 288,000, at about tick 100,000: gate on (main a41e6c44, run 51135876665) 11 in the Nether or beyond, 37 holding the kit and 15 still at gear; gate off (issue-gate-off 89a9aec6, run 51138046838) 38 in the Nether or beyond and 3 at gear. Both pairs that switched the gate on began at stone_pickaxe snapshots.

Read from the gate-on arm's ledgers: the food row waited nights on the surface (12 bots, about 109,000 idle ticks), and at the gear stage the arm had 170,000 more idle ticks than the gate-off arm, nights waited for wood after the armour row's mining; in the bots read the armour row ended on its 24,000 clock with 1 of 4 pieces.

The gate comes back when a from-spawn pair of 84 bots an arm shows it level on Nether entries.

## Evidence

- Full CI on the head e03c1ea6: run 51169034791, success. (CI 51163223268 on the first commit c678ea5d failed on exactly those three expectations and nothing else.)
- The same one-line change raced as the off arm above (issue-gate-off 89a9aec6, run 51138046838).

## Not verified

- The two cases are open again as recorded failures (a skeleton's arrows at 13,240 in 168-arrow-three; an escape with no progress in 186-escape-noprogress); neither is fixed here.
