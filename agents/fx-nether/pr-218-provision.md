Part of #218

DRAFT: the second after arm (request 481) is not read yet; the READY line waits for it.

## What

A rods run eats what it brings, and the stocking before the descent had no floor. Counted from ledgers (iron_kit snapshot of race 48481289227 lane 5, races 48787495726 and 48805720175, 16 bots): all 9 bots that reached the spawner ate the 41 to 49 food points they entered with, 7 of 9 ended holding 0 at 1 to 3 rods, and the one bot with 7 rods ate its 49th point at the 7th rod. On seed cold the second stocking ended on "the look for animals is over (6 walks failed running)" and the bots went down with 0 food points; once underground the portal's own food check cannot look ("no animal lives under rock").

- `Plan::provision_gate` (second stocking of `clean_flow`, before the descent, so before the portal is lit): under `nether_food` 72 points (config/goals.toml) the look for animals goes on past its clock, six failed walks move the look on (`Plan::gate_turn`, up to `GATE_MOVES` 6 relocations) instead of ending it, and every night is waited. Over when the floor is met or `GATE_CLOCKS` 4 clocks (24,000 ticks) are spent; then down as it is.
- `Plan::gate_perch`: with the gate held and a walk failed, a bot standing on a tree's crown takes `canopy_down` first (the first after arm showed every lane stuck on a spruce crown the climb to the open sky ends on, 12 over the ground, every walk `NoPath`).
- The night's number: wall 27's wait named its night `day_time / 24_000`, always 0 (`World::day_time` is the time of day). It is now `night_of(day_count, day_time)`, turning at noon (`NIGHT_TURNS_AT` 6,000), so one evening from dusk near (11,342) across midnight to the morning after is one number; `gate_night` forgets an earlier night while the gate holds. With no gate the wait is one night a run, as wall 27 says (on main it was every night in fact).
- Ledger notes, all counted: "provisions: held on the surface", "provisions: the look moves on", "provisions: down off the crown", "provisions: the floor met", "provisions: the gate given up".
- Tests: crates/plan/tests/provision_gate.rs (6), `the_gate_takes_the_bot_down_off_a_crown_once_a_walk_failed` (crates/plan/tests/iron_search.rs). Docs: wall 35 in docs/problems/fortress-search.md; brain food-and-hunting.
- Not in this change: the spare pickaxe (the spares row and the Nether kit already make them; median 1 pickaxe broken in the Nether in the 16 ledgers).

## Evidence

Seed cold, the iron_kit snapshot of race 48720489137 lane 4 (not an exact resume), 8 lanes of 1 bot, cap 90,000. CI: run 48995302486, green on 4d48c6da.

Before, main 2d920ebd, race 48949287956:

| lane | look over on failed walks | food points at "stocked again" | stage | ending |
|---|---|---|---|---|
| 0 | 1 | 0 | nether (0 points held) | death, piglin brute |
| 1 | 1 | 0 | iron_kit | death, zombie |
| 2 | 1 | 0 | iron_kit | cap |
| 3 | 1 | 47 | iron_kit | no progress, escape |
| 4 | - | - | iron_kit | death, zombie (tick 1,920) |
| 5 | 1 | 0 | iron_kit | death, inWall |
| 6 | - | - | iron_kit | death, zombie (tick 1,580) |
| 7 | 1 | 0 | iron_kit | death, skeleton arrow |

First after arm, dd438a88 (the gate without the crown descent), race 48964450627: "held on the surface" 8/8, "the look moves on" 41 times in 7 lanes, "the floor met" 0/8, "the gate given up" 7/8 (six relocations spent 2,600 to 3,200 ticks in, never off the crown), food at "stocked again" 36, 0, 18, 0, 0, 0, 0, 0; Nether 3/8 (before 1/8), spawner 1/8 (0/8), deaths 5/8 (6/8). The floor was met by no bot, which is why the crown descent was added.

Second after arm (the gate, the crown descent and the night number), race AFTER2: PENDING.

## Unverified

- One world (seed cold, one snapshot place). The before and after arms are not an exact resume.
- "Part of": no bot is shown past the rods step by this change.
