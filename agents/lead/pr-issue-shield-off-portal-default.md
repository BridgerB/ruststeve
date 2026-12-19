Turns on the arrival shield's wait by the portal (#502): `config/shield.toml [arrival] portal_clear = 4`. The revert is `portal_clear = 0`.

What changed:
- `config/shield.toml`: `portal_clear` 0 to 4, with the races it rests on in its comment.
- `plan::shield_arrival`: the test that pinned the compiled value now expects 4 and that the row waits.

Why on: so the next from-spawn sprint is its check. Bots that arrive in the Nether holding iron begin the shield row at the portal and fail to place a furnace or table there; shields made on arrival were 0 of 22 attempts in sprint 50340631747 and 1 of 26 in race 50310904416.

Evidence (the same as #502; switch at 4 on a copy branch, 8 bots a lane, cap 12,000, from sprint 50340631747's `nether` snapshots, each pair one world):
- fresh-163953381857140516: ON run 50410782536, OFF run 50400229419. Shields made 6/8 against 0/8.
- badlands: ON run 50417558075, OFF run 50419288500. Shields made 5/8 against 0/8.
- Deaths 5/16 against 3/16 in the first 12,000 ticks; two of the ON deaths are one magma cube event in a shared world.
- CI: run 50428629344 green on a0cefdd0. That head differs from main (787a1d9f) only by this change.

Unverified:
- No from-spawn race has run with the wait on. The next sprint is that check: shields held on entering the fortress, and Nether, fortress and spawner counts against sprint 50389769705 (37, 17, 1 of 84).
- Whether a held shield gets more blaze rods.
- 5 of the 16 ON bots made no shield (2 skipped the row, 3 still refused a place; the second cause is not read yet).
- The death count is two worlds: it shows no drop and cannot rule one out.
