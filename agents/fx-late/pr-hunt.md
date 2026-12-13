# The active pearl hunt: stalk the endermen, fight from a perch 3 up

Part of #225. Branch `issue-fx-late-hunt`.

## Why

12 ender pearls is at 0 of 479 tries. It is a rate wall: on main, 16 lanes from a forest snapshot (race 48533817814) made 67 kills in 1,156,240 hunt ticks, 0.58 per 10,000, and 12 pearls are about 24 kills. Split by the ledger's notes: 65.2% of the hunt the bot stood in its burrow with a calm ticking enderman near that the mouth could not see or reach (39.4% no line of sight, 16.4% beyond 36), 19.2% it moved a 39-block burrow, and 4.1% it was busy with an enderman. A kill itself costs 635 ticks.

## What changed

`active_hunt = true` in `[pearls]` (`config/goals.toml`), in `EnderPhase::Hunt` only; the way home's top-up keeps the burrow.

- `stalk_task`: with no perch, a walk toward the nearest calm enderman known that is not skipped, to within 16; four walks an enderman, then it is skipped. A pearl on the ground within 16 is walked to first and stepped to from 4 (`stalk_collect`).
- `perch_here` / `perch_spot`: on the walk, a perch is taken where the feet stand as soon as a calm ticking enderman is in line from a perch's top within the provoke range: open floor, the column open 5 over the feet, the 8 cells round it open, a side with a floor for the step off, no drop or lava within 1.
- `row_perch`: a pillar of 3 burrow blocks under the feet (3 blocks against the burrow's 38), the provoke by gaze from the top, the strike when the enderman's box is within 3.0 of the eye (the torso, or the feet where the torso look would be a stare), a step off for a pearl or after 600 ticks with none in line.
- A pillar, not a roofed cell: an enderman's melee box is its own 2.9 high, grown 0.83 sideways and not up, so feet 3 over the floor are out of it; under a two-high roof the bot was hit in 3 of 5 real parity runs (e08-near, `docs/problems/pearls-model.md`).
- Every path writes a counted note: `perch at`, `perch built at`, `fight enderman N from the perch`, `perch left: none in sight`, `perch left: pearl N on the ground`, `stalk enderman N`, `perch: hurt by an enderman`, `enderman N out of the perch's reach`, `perch fight over the cap`.
- `docs/problems/pearls-hunt.md` wall 6 and the `pearl-hunt` brain note.

## Evidence

Tests (probes 48958459571, 48960793152): the model: an angry enderman comes to the foot of a pillar of 3 and never hits the bot on it in 600 ticks; 7 iron strikes from the top kill it. The rows on a hand-built world: 4 new tests, the 28 burrow tests unchanged (32 of 32). The closed loop on 3 seeds: perch, provoke, kill, no hit, no burrow.

The model forest, 3 seeds x 36,000 ticks, natural spawns (probe 48960793152; development evidence, the model is not the server):

| seed | burrow: kills / pearls picked | active: kills / pearls picked | hits on a perch | min health |
|---|---|---|---|---|
| 21 | 5 / 2 | 26 / 14 | 0 | 20 |
| 22 | 11 / 7 | 27 / 14 | 0 | 20 |
| 23 | 3 / 2 | 23 / 12 | 0 | 20 |

The paired race (8 lanes x 1 bot, seed wreck-treasure, `race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-4.tar.zst`, cap 184960): PENDING, requests 474 (main) and 434 (this branch); they run when the queue has room (late-game races wait behind the road).

| arm | run | kills | hunt ticks | kills per 10k | pearls picked | pearls_12 | deaths | perches built | fights from a perch | hits on a perch |
|---|---|---|---|---|---|---|---|---|---|---|
| main | | | | | | | | | | |
| fix | | | | | | | | | | |

CI: green, run 49044400502 on 60f83dd5 (main 88de4de1 merged).

## Not verified

- The geometry on a real server: the perch is proven in the model and by the jar's rule only until the fix arm is read.
- An angry enderman that never comes into reach holds the bot on the perch (noted every 600 ticks). One angered with the bot on the ground gets the old sealed pocket, not a perch. A perch is only taken on open floor.
