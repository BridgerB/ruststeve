# fix(sim): a bed's night as the server has it: head, sleep, skip, wake; cases 176-bed-night, 176-drown-lift (176)

Part of #172 (exact cases), issue #176 (176-drown-lift: the bed and the wall trap in the case where the real bot crafted and climbed).

**What changed.** The model's bed (`crates/sim/src/bed.rs`, `survival.rs`, `lib.rs`) now plays a bed's whole night as the 26.1.2 jar does. Each piece was read with javap first: probes 49080446082, 49081135575, 49081655846, 49082365739 and 49091730555, with the class and bytecode lines in agents/repro-case/STATE.md.
- **The head.** A bed item faces the player's look and lays its head beyond the foot (`BedBlock.getStateForPlacement`, `setPlacedBy`). Before, the model laid the foot alone, facing north, and the bot's placing timed out on the missing head.
- **The sleep and the skip.** The sleep counter runs to 100 (`Player.tick`). The night is skipped only when enough players sleep (`SleepStatus.sleepersNeeded`): the clock moves to the next multiple of 24,000 (the `wake_up_from_sleep` marker, `ClockTimeMarker.resolveTimeToMoveTo`) and a `set_time` carries the clock. `announceSleepStatus` says "sleep.skipping_night" or "sleep.players_sleeping a n".
- **The wake.** A sleeper wakes at the skip, at dawn (the bed rule), or on the client's STOP_SLEEPING (`handlePlayerCommand`). The model used to keep STOP_SLEEPING as a violation and hold the sleeper at the bed. On waking: the wake animate, the bed no longer occupied, pose standing, the sleeping pos cleared, and the stand-up place from `BedBlock.findStandUpPosition`'s offsets through `DismountHelper.findSafeDismountLocation`, facing the bed and sent as a teleport.
- **A sleeper's move.** It is measured from the tick's first good place (`handleMovePlayer`).
- **The case's count.** `case.toml` gets `start.sleepers_needed`: the recording's first "sleep.players_sleeping a n" after the cut. A race's server holds all of the race's bots, so #176's bot was told "1 of 9" and the night could not pass.

**How it was found.** The day-count fix (#449) got 176-drown-lift through its craft. The director then kept the bed-wake gap on the list. A case cut before the real bot's bed (176-bed-night, cut 36,000) showed the model's gaps one by one:
- the foot laid alone (probe 49083051885);
- once the head was laid, the sleeper sent back into the bed, then "escape-wall" for 12,000 ticks (probes 49084088921, 49085487582). That was the 8:20 PM symptom of #176;
- `--decide` named the body as the cause (probe 49090607132): the model measured a sleeper's move from the bed, not from the tick's first good place.

With all of it (probe 49092297345), the case follows the recording through the night. It lays the bed at 36,409, is asleep at 36,411, is told "1 of 9" at 36,412, stands up at (-84.5, 15, 440.5) in both worlds, and starts the same stairs at 36,440.

**Tests.** 8 in `crates/sim/tests/beds.rs`, 4 of them new or changed:
- the skip on the 101st tick to 24,000, with the stand-up at (-0.5, 64, 2.5) at yaw -90;
- the dawn wake at tick 78;
- STOP_SLEEPING;
- 9 needed: no skip, and the count told.

A further new test covers the bed laid with its head. The night test's move now comes a tick after the use.

**Cases.** Two new, both "passes":
- `cases/176-bed-night`: rs-l03-b06, cut 36,000, stop 38,680, `sleepers_needed = 9`. It guards the bed night above.
- `cases/176-drown-lift`: cut 38,400, stop 40,940, day 1. Kept as the director asked (Dec 13 12:20 AM). Its `case.toml` says that today's plan holds the race's stairs at 38,656 on the recording's own world too ("tool reserve: 158 pickaxe uses left, 162 to climb"; likely f519792c), so it lives. Its drown is not reproduced on today's code, and #176 stays open.

**Evidence.**
- Pre-CI probe 49093420954 on 73f56b74 (both cases cut and marked passes): the cases test is green, with every case at its status.
  - 168-arrow-bamboo and 168-arrow-shielded pass, as main has them since #450.
  - 168-arrow-jungle, -stairs and -three die at 33,880, 55,580 and 13,240.
  - 188, 218 and both 395 cases stop.
  - Every other case passes.
- CI: run 49097513181 on be321e889c4ef20c3ce90168d9ca4f1dcd886f71, success.

**Unverified / not in this PR.**
- The weather's reset at a skip, the CLIMBABLE and INVALID_SPAWN_INSIDE tags' members, and `NodeEvaluator.isBurningBlock`: the model uses vanilla's lists, said so in the code, not read from the jar.
- The clock's own tick inside the skip's tick (`tickTime` after the move) is not checked.
- 176-bed-night parts from the recording later (Passed 49,000): today's plan against the race's code.
