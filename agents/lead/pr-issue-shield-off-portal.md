The shield made on arrival in the Nether waits until the bot is clear of its portal. Behind a switch, off (`config/shield.toml [arrival] portal_clear = 0`), so nothing changes for a bot on main.

Why: bots arrive, begin the shield row at the portal, and the furnace or table place is refused there (`NoRoom`: the planner never places by a portal). In the 9 AM sprint (50340631747) 14 of 21 failed arrival-shield attempts ended on that refusal, and shields made on arrival were 1 of 26.

What changed:
- `config/shield.toml [arrival] portal_clear`: cells from a nether portal block inside which the row waits (0 is off; the races ran 4).
- `plan::shield_arrival` (new, pure): `waits` and `portal_near`, with unit tests on hand-built views.
- `Plan::shield_waits_portal`, asked in `nether_shield` before the row begins. The leg goes on (its walk or tunnel leaves the portal) and the row begins once clear. Ledger notes: "shield waits: by the portal" and "shield: clear of the portal".

Evidence (switch on at 4, on a copy branch; 8 bots, cap 12,000, from the 9 AM sprint's `nether` snapshots; each pair is one world):
- fresh-163953381857140516 (lane 3): ON run 50410782536, OFF run 50400229419. Shields made 6/8 against 0/8. Waits noted in 8 bots, clear in 8; places refused 1 against 8.
- badlands (lane 0): ON run 50417558075, OFF run 50419288500. Shields made 5/8 against 0/8. Waits noted in 5 bots, clear in 5.
- Together 11/16 against 0/16. Deaths 5/16 against 3/16: no lane's deaths differ beyond one event in a shared world (two magma cube deaths at one place in the badlands ON arm).
- CI: run 50424318122 green on 7348c28d.

Unverified:
- A from-spawn race with the switch on; whether a shield held changes the blaze fight (rods).
- 5 of the 16 ON bots still made none: 2 skipped the row ("gather would be a trip") and 3 still met a refused place, two of them after clearing the portal, so that refusal has a second cause not read yet.
- Two worlds, 8 bots each sharing one arrival: closer to 2 samples than 16.
