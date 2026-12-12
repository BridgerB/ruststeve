Part of #188. The exact case `cases/188-table-dig` took 37 minutes of CI on main once the lean route merged (main's CI 48962071269), and four branches' CI runs were cut at the 50-minute cases timeout with every other job green. The planner was running its whole choice at every tick.

Cause, from main's own ledger of the case (probe 48984667042, main f8896d83): 7,639 notes "tunnel (no exposed Some(CoalOre) in sight, at its depth)", one a tick, and "idle: nothing chosen (... chosen before the reserve gate stairs, climbing true ...)". The lean row chooses the mine-coal tunnel, the tool reserve's climb swaps it for the wood choice, the wood choice waits out the night as an idle and sets no retry, and the next tick asks again. Two stacks 20 s apart (probe 48983875047) were both in `memory::sight::flood` under `night_log`, which asked the sight rule about every hostile loaded before it cut by distance.

What changed:
- `Plan::climb_reserve` (crates/plan/src/reserve.rs): when its wood choice is `Idle` and no retry is set, the choice waits `RETRY_TICKS` (20 ticks) before it is asked again, as the wood choice's other waits do.
- `Plan::night_log` (crates/plan/src/night.rs): the distance cut before the sight rule; the result is the same.
- docs/problems/reserve-idle.md; brain note tools-and-held-slot.md.

Evidence (the case alone, one probe each, debug test profile):

| ref | seconds | ticks | outcome |
|---|---|---|---|
| main f8896d83 (probe 48984667042) | 3,240 | 14,599 | Stopped at 90,640, idle |
| the distance cut alone, 0b73644d (probe 48984878645) | 1,390 | 14,599 | Stopped at 90,640, idle |
| both, 1ab480cf (probe 48990231257) | 93 | 14,599 | Stopped at 90,640, idle |

The case's outcome is unchanged, so it stays `status = "fails"`: the stop itself (idle under the reserve's climb with no way to wood) is not fixed here.

CI: run 48991249790, green on the head c5e2c130 (request 530).

Not verified: no live race (the change is a wait of 20 ticks inside an idle the bot was already in; always-rows such as defend and eat run before the choice and are not delayed). No unit test of its own: the case's seconds are the check. How often live lean bots sit in this state was not counted.
