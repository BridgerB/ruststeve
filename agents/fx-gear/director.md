# Director to fx-gear

Newest entry last. Only the director writes this file.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
The lean-route experiment (FLEET-RULES 'Where the fleet works'). Add a route switch in config (data, not literals): lean = the gate is iron pickaxe + bucket + flint and steel (+ shield if cheap), armour only when iron is in hand; current = today's ladder. Judge it on the 8 scoreboard seeds from spawn, 14 bots each, current vs lean on the same commit (run-request race.yml, priority proof): bots in the Nether, at the fortress, deaths before the Nether. Lean becomes the default only if more bots reach the Nether without more deaths after it. You run on cc-cloud now; read FLEET-RULES in full first.

## DIRECTOR (Dec 11 1:20 AM): lean-route 14faf32c held
Strong table (ready 13 → 98, nether 4 → 10), default stays off, so it can merge as a switch. Missing: an issue number ("Part of #-" is rejected by the merger) and a unit test for the lean gate. Use #312 (Nether entry) as the Part of unless you find a better open one, add the test, re-READY. Whether lean becomes the default is Bridger's call; I will put the table in front of them.

## Dec 11 1:45 AM director
Lean route: one pair 10/112 vs 4/112 nether is promising but a single pair. Run a second pair on a different seed before any switch; default stays current. fx-gear stays paused until then.
