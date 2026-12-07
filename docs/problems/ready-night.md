# The night during the kit's stocking (gear -> ready leg, #167, fx-ready)

With the kit made (the gear, a water bucket, a bucket, flint and steel) the race climbs to the open sky for its second stocking (`Plan::clean_flow`): food, the cook, logs, then ready. A dusk that falls during that stocking met the night's own rule (issue 81 approach 12, `Plan::night_mine`): a held pickaxe works the night down its mine row's stairs. The two rules pulled opposite ways, one stair at a time.

## Needs
- A bot with the kit made and the second stocking under way spends its night at the top: sheltered there, not mined.
- Its climb to the open sky does not cut up through its own night shelter (a hut's roof, a shaft's seal).
- Every new path writes a ledger line, counted: "night: mining held back, kit stocking (<row>)" and "night: climb waits" (each once a night).

## Risks
- A night with no shelter block held and stone under the feet is waited out bare at the top (`Phase::Bare`), as any night with no pickaxe is; hostiles are met by the defend row as before.
- The climb's wait holds only while the night's phase is a shelter (`Hut`, `Shaft`, `Pocket`, `Step`, `Seal`, `Cover`, `Sheltered`, `Bed`); at dawn (`Out`) it climbs as before.
- Other legs keep approach 12: the hold reads `Plan::kit_stocking` (aim `Race`, not readied, the kit made, not the Nether kit's row).

## Done (world terms)
From #167's own snapshot `race-47778094173/snapshot-gear-47778094173-race-47778094173-lane-0.tar.zst` (seed typecraft, 2 lanes of 4 bots, cap 36,000), no bot of the after arm cuts stairs down for its night mine and back up for the kit's climb in turns; the held-back note is counted; the stops in stairs at the cap are compared with the before arm on main.

## Wall 1: the night's mine against the kit's climb

### The last recorded failure (race 47885744408, main c152ddb2, #167's repro)
- **rs-l00-b03** (lane 0): the kit made at 18,540 under rock; up to the open sky by 19,860 ("cook-fuel" wants planks). At 20,220, dusk: "wood: no log walk after dusk", "night: mining (mine-iron)", "stairs down (no exposed Some(IronOre) in sight with a route)" for 60 ticks; one stair under rock, `open_sky` false, "stairs up toward the surface … (the kit is made: up under the open sky before the cast)" for 60 ticks; and again: 38 turns from 20,220 to 27,300 (`fx-ready-scripts/flip.ts`). The cook phase's 61 tasks ran out at 27,920 ("cooking given up"); the lava hunt's own stairs began at y 84 at 28,660 and were at y 1 when the cap came at 36,000.
- The same turns in 2 of 8 bots of the before arm (l00-b01 2, l00-b03 38) and 3 of 8 of the arm on 24efa5c9 (race 47885750881: l00-b02 26 turns 16,660-24,340, l00-b03 16, l01-b01 2); every one began with "night: mining (mine-iron)" inside the second stocking.
- Neither arm brought a bot to ready; 3 of 8 in each stopped in stairs at the cap (#167's signature).

### Cause (structural)
Two rules each own the bot's height and neither knows the other. `clean_flow` re-asks "under rock?" at every choice and climbs; the night (`night_wood` -> `night_mine`) is asked from the stocking's own wood gather, under the sky, and sends the bot down. Each undoes the other within one task; the night's mine is noted once a night, so the turns were silent in the ledger.

### Fix
- `Plan::kit_stocking` (lib.rs): aim `Race`, not readied, not the Nether kit's row, `stock_logs` set, `kit_made`. While it holds, `night_mine` returns `None` (noted once a night with the count of choices held back) and the night goes to its shelter at the top (`night_log`, then `night_step`: the hut from held cobblestone, else the hand dig-in, else bare).
- `Plan::night_shelter_held` (night.rs): while the night's phase is a shelter, `clean_flow` does not climb out of it (the hut's roof makes `open_sky` false; wall 11 of overworld-leg.md had the same shape for the cook's hut, `hut_blocks`).
- Tests (`crates/plan/tests/night.rs`): `the_kit_stocking_is_not_mined_at_night`, `the_kit_climb_waits_in_the_night_shelter` (with its control: the same roof climbed out of with no shelter begun).

### Judged (#167's snapshot, typecraft, 2 lanes x 4 bots, cap 36,000)
| arm | ref | turns (night mine <-> kit climb) | bots in turns | held back fired | climb waits fired | stairs at the cap | ready |
|---|---|---|---|---|---|---|---|
| before | main c152ddb2, race 47885744408 | 40 | 2/8 | - | - | 3/8 | 0/8 |
| before | 24efa5c9, race 47885750881 | 44 | 3/8 | - | - | 3/8 | 0/8 |
| after | 4df3f5ff, race 47902307114 | 0 | 0/8 | 2 (l01-b02, l01-b03) | 1 (l01-b02) | 2/8 | 0/8 |

- l01-b03: held back at 23,860, dug a near log for the cook's fuel, cooked through (30 pieces, 2 shields, an iron pickaxe), stocked at 24,640 and began the lava hunt's stairs at 24,800; at y -27 by 29,760.
- l01-b02: held back at 18,100; its hut's blocks ran out and it waited; the cook's 61 tasks were spent and it began the lava hunt at 18,180, at y -33 at the cap.
- The two stops in stairs at the cap left are the lava hunt's own stairs and its tunnel at depth (l01-b01, l01-b02), not this wall: #167 stays open for them. No bot reached ready in any arm.
