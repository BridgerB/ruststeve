# fix(kit): the nether kit's budget spares the stone press, the table stays for the shield

## What changed

Two switches in `config/shield.toml` `[kit]`, both off, so behaviour on main is unchanged until they are flipped.

- `press_free`: a stone press begun inside the Nether kit's choice is no longer counted against the kit's 16 tasks (`KIT_TASKS`). Ledger note when it fires: "nether kit: a stone press, not counted".
- `table_stays`: while a shield row is still to make and a placed crafting table stands at hand, the kit row neither crafts a new table nor takes the placed one up. Ledger note: "nether kit: the table stays for the shield".

The rules are pure functions in `plan::shield_arrival` (`press_free`, `table_stays`, `KitRules`) with a unit test.

## Why

The 1 PM sprint of Dec 19 (run 50533496081, main 51442cfa, 84 bots from spawn): 0 of the 41 bots that reached the Nether carried a shield in, and 5 of the 7 that reached a blaze spawner fought with none (rods_7: 0 of 7). The shield row belongs to the Nether kit at the lit portal, and 28 kits were given up: in 20 of them 4 to 15 of the last 17 tasks were stone presses, in 6 the table was placed for the shield and taken up again by the kit's "table held" step five or six times with the shield one craft away.

## Evidence

- Probe 1510 (run 50551690043): plan clippy and tests green on ca4dcec0.
- Firing run 50554606957 (switches on, the sprint's lane 3 iron_kit snapshot, 2 x 1): the press was spared 10 times and the kit ended whole ("nether kit held (4 pickaxes and 1 tables held before the portal)"); no shield, the bot held no iron at the portal.
- Firing run 50564894003 (switches on, the sprint's lane 2 iron_kit snapshot, 4 x 1): 3 bots reached the Nether, 2 of them with a shield (1 and 2 held); "the table stays for the shield" fired 2 and 5 times; 0 kits given up.
- CI green on ca4dcec0 (run 50571574231).

## Unverified

- No paired arm yet: the switches stay off in this PR. Flipping them needs 8 bots an arm on the iron_kit snapshots, judged by shields held at the Nether stage with the iron_kit > nether pass rate not dropping.
- A bot with no iron left at the portal still makes no shield (1 of 3 in the second firing run); that needs its own change.
