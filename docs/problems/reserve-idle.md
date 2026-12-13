# The reserve climb's wait asked at every tick (#188, fx-ready)

Case `cases/188-table-dig` (cut from race 48848845600's rs-l00-b00 at 79,200: a cave at y -43, the old route's armour, no iron pickaxe) took 37 minutes of CI on main after the lean route merged (main's CI 48962071269), and four branches' CI runs were cut at the 50-minute cases timeout with every other job green.

## Needs
- A planner choice that ends in a wait is not asked again at the next tick.
- The case runs in about the time its ticks take (14,599 ticks, a minute or two).
- The case's outcome does not change (it still stops: `status = "fails"`).

## Wall 1: the whole choice at every tick

### The last recorded failure (probe 48984667042, main f8896d83)
- 3,240 s for 14,599 ticks; "Stopped at 90,640, no progress for 4800 ticks, idle".
- The ledger: 7,639 notes "tunnel (no exposed Some(CoalOre) in sight, at its depth)", one a tick to 93,778; "idle: nothing chosen (aim Race, chosen before the reserve gate stairs, climbing true, reserve retry_at 0, ...)"; "tool reserve: climb out for wood" once; "want Coal 1 for goal gear-lean".
- Two stacks 20 s apart (probe 48983875047): `Plan::step_inner` -> `reserve_gate` -> `climb_reserve` -> `choose` -> `night_wood` -> `night_log` -> `seen::entity_seen` -> `memory::sight::flood`.

### Cause (structural)
`step_inner` asks for a choice whenever the task is `Idle` and `retry_at` has passed. The lean plan's row (gear-lean wants coal) chooses the mine-coal tunnel; the tool reserve's climb (`climb_reserve`, on: no pickaxe makeable, under rock) swaps it for the wood choice; by night the wood choice waits bare (`Idle`) and sets no retry. So the next tick asks again: `Plan::mine`'s scans, the gates, and `night_log`, which asked the sight rule (a flood of the open cells from the eye) about every hostile loaded before it cut by distance. A live bot in this state also writes a note a tick.

### Fix
- `climb_reserve` (reserve.rs): when its wood choice is `Idle` and no retry is set, `retry_at = tick + RETRY_TICKS` (20), as the wood choice's own waits have.
- `night_log` (night.rs): the distance cut (`log_guard`) before the sight rule; the result is the same.

### Judged (the case alone, a probe each, debug test profile)
| ref | seconds | ticks | outcome |
|---|---|---|---|
| e8ea059f (probe 48984673658) | 587 | 12,779 | Passed at 91,980 (alive and moving past the stop) |
| main f8896d83 (probe 48984667042) | 3,240 | 14,599 | Stopped at 90,640, idle |
| 0b73644d, the distance cut alone (probe 48984878645) | 1,390 | 14,599 | Stopped at 90,640, idle |
| 1ab480cf, both (probe 48990231257) | 93 | 14,599 | Stopped at 90,640, idle |

The stop itself (idle under the climb with no way to wood, #188) is not fixed here; the case stays `fails`.

## Wall 2: any choice that comes to nothing, asked at every tick (case 187-idle)

### The last recorded failure
- Case `cases/187-idle` (29,439 ticks): 175 s on main's #413 head and 174 s on #414's, over 360 s from #415 (issue-167-lean-gate) on (probe 49042573225), 1,481 s on #415's head and 1,925 s on main 88de4de1 (ops). With the lean gate kept the case's bot no longer goes back to the iron row ("Passed at 110,920, reached iron_kit" before; "Passed at 119,360, alive and moving 6000 ticks past the stop" after): it idles, "idle: nothing chosen (aim Race, chosen before the reserve gate idle, climbing false ...)" 15 times (one in 1,200 ticks).
- Four stacks (probe 49045320764, on d24b00d7): `hunt::prey` under `Plan::always`; `exposed_near` under `bow_kit_string_source` under `nether_task` (twice); `near_block_within` under `cache_gate`. No one scan is the cost: the whole choice runs at every tick while it comes to nothing.

### Cause (structural)
Wall 1's fix gave one waiting choice (the reserve climb's wood choice) a retry. Any other choice that returns `Idle` without setting `retry_at` (here the race's nether task with the kit's string search and nothing to do) is asked again at the next tick, all of it.

### Fix
`Plan::step_inner`: after every gate, once `IDLE_RUN` (20) choices in a row came to nothing, each next one waits `IDLE_WAIT` (5) before the choice after it, counted in `Plan::idle_waits` and given in the "idle: nothing chosen" note; any other choice resets the run. A wait on every idle (9d7c9b60) broke 12 plan tests (beds, portal way, spawn bed, spawner pocket: chains that idle a tick between steps, probe 49048045455), so a short idle chooses again at the next tick as before; and a 20-tick wait after the run still delayed two (a bed picked up after the wake, a portal walked into after the lava was sealed: probe 49051847628), so the wait is 5 ticks. The always-rows (defend, eat, escape) run before the choice and are not held. Test: `crates/plan/tests/idle_retry.rs`.
