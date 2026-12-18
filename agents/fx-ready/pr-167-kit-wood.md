# fix(plan): cast first carries the descent's wood, 6 logs

Part of #167 (lean-gate.md wall 8).

## What changed
- `config/goals.toml` [survival] `cast_logs = 6` (new rule in `make::Survival` and `make::SurvivalRules`; 0 keeps `world::stage::READY_LOGS`, the old bar of 4). The comment carries the count it comes from.
- `clean_flow` (lib.rs): cast first's log bar before the descent is `cast_logs`, taken under the open sky only: a bot whose kit is whole under rock with `READY_LOGS` held goes down as before (no new climb for the logs past them). Note "cast first: the descent's wood" when the new bar holds a bot the old one let go (field `cast_wood_noted`, serde default).
- Tests: crates/plan/tests/cast_first.rs (`the_carry_is_more_than_the_old_bar`, `under_the_sky_the_old_bar_is_short_of_the_carry`, `under_rock_the_old_bar_still_goes_down`; the descent helper holds `cast_logs`), remake.rs's kit holds `cast_logs`. Case: cases/167-kit-wood (rs-l01-b00 of race 49185059214, cut at 32,700; status fails, the sim does not cross a portal; the fix read from the ledger). Docs: lean-gate.md wall 8; brain route-switch.md.

## Evidence
- The count (wall 8's table): on main (race 49185059214, walls 5 and 6), cast-first bots began the descent with 29 to 35 sticks' worth and the entrants spent 16 to 30 of it before the Nether (a table 8, the ladder row's two crafts 14, 8 or 9 stone pickaxes, 3 or 4 of them the nether kit's at the lit portal); l01 ran dry on a 20,000-tick lava hunt and climbed for wood to the cap. The most any entrant of three races spent was 34; 6 logs are 48.
- Case 167-kit-wood (probe 49197554269): "the descent's wood" (4 of 6) at 32,841, 6 logs and the descent at 33,039, portal lit 46,390, at the portal with 10 planks and no climb; the recorded bot climbed for wood to the cap.
- One AFTER arm, iron_kit snapshot of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off:

| arm | ref | Nether | median | fortress | spawner | wood at the Nether | climbs for wood after the descent |
|---|---|---|---|---|---|---|---|
| before | main fe95e3de, race 49185059214 | 5 of 8 | 43,340 | 4 of 8 | 0 of 8 | 3 to 15 | 1 bot |
| after | 0293a20c (main 6443bd36 + this), race 49199614969 | 7 of 8 | 49,920 | 5 of 8 | 2 of 8 | 12 to 33 | 0 |

Firings: "cast first: the descent's wood" in 7 of 7 cast-first bots (l06 died before the kit). CI: 50243210595 green on 3b40bab7 (lint, tests, cases incl. 167-kit-wood, worlds, walk).

## Not verified / caveats
- One arm of 8 on one world; the BEFORE is reused (main's only change since fe95e3de is the sim's, #481).
- The median is later because the two bots that now get in are slow (54,560 and 73,900, one after a 45,220-tick hunt with 14 pickaxes); the first five are 38,960 to 49,920. The descents began no later (24,140 to 31,680 against 26,880 to 33,100).
- The case's main arm was not run (the probe was cancelled during it).
- Not in this PR: a fallback at depth when the wood runs short anyway (the next wall, judged against this one).
