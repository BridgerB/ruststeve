# fix(plan): cast first on the lean route, keeping the logs (Nether 5/8 vs 1/8)

Part of #167. On the lean route, once the kit is whole, the bot no longer does the second stocking (meat hunt, bow): it stocks only the stock row's wood until it holds 4 logs, then goes straight down to the descent and the cast. With the logs short and dusk near, the wood gather shelters until dawn first: 7 of the 8 judged bots did (night huts of about 4,000 to 5,500 ticks), and the 5/8 includes that wait. The switch is data: `config/route.toml` `[switch] cast_first = true`.

What changed:
- `crates/world/src/stage.rs`: `ROUTE_CAST_FIRST`, read from `config/route.toml` at compile time (as `ROUTE_LEAN`).
- `crates/plan/src/lib.rs` (`clean_flow`, the second stocking): with `Plan::cast_first` (default: the switch) and the lean route, fewer than `READY_LOGS` (4) logs held -> `Flow::Stock` (the stock row's wood), noted once "cast first: logs before the descent"; with the logs -> readied, noted "cast first: no second stocking", the bow kit closed, `Flow::On`.
- Tests: `crates/plan/tests/cast_first.rs` (6). Tests that read the second stocking (`night.rs` `race_plan`, `bow_kit.rs` `the_clean_flow_runs_the_kit_on_a_ready_world`) set `cast_first = false`.
- Cases (CI 49098991233 red on these two only, main green; ledgers in probe 49100804908): `168-arrow-jungle` fails -> passes (straight down at 33,011, 500 ticks before the recorded arrow death on the surface); `172-water-ladder` stays passes with its idle limit raised from 4,800 to the race's 24,000: at 37,844 it holds 3 of 4 logs with dusk near and shelters in a night hut at y 5 until dawn (38,000 to 42,600), which tripped the old 4,800. Its water escape still holds (out of the water at 31,844). Reasons in each case.toml.
- `docs/problems/lean-gate.md` walls 2 (the dropped first version) and 3 (this); brain `route-switch.md`.

Evidence: one pair, the lean `iron_kit` snapshot of race 48720736143 lane 0 (typecraft, exact, 8 lanes x 1 bot, cap 72,000, revive off):

| arm | ref | Nether | median to the Nether | casts begun | climbs to the sky after the kit | "tool reserve: climb out for wood" | deaths |
|---|---|---|---|---|---|---|---|
| before | main 9d36cb05, race 49074648531 | 1/8 | 52,420 | 4 | 6/8 | 5/8 | 1 (wolf, overworld) |
| after | 291b7108 (main 9d36cb05 + this), race 49079393471 | **5/8** | **40,880** (39,220 to 49,220) | 7 | 0 | 4/8 | 4, all in the Nether |

Firings in the after arm: "cast first: logs before the descent" 8/8, "cast first: no second stocking" 8/8; "lava hunt: dry" 1/8. The five that entered held 20 food points at entry.

The first version (no logs either, 4d846f44) went 0/8 against 5/8 (race 49029754961) and was dropped: the lean bot gets its logs at the second stocking, and without them all 8 climbed out for wood mid-descent and the 3 that lit a portal were sent back up by the nether-kit row's wood. This version keeps the logs.

Main's own before on this snapshot: 5/8 on dc5854f8 (fx-gear's race 48998613657, base main e01fdeed) and 1/8 on 9d36cb05. Read from both arms' ledgers, the main difference is #350 (issue-342-weak-pick), which adds `climb_margin = 36` to the tool reserve's climb need. On 9d36cb05, lanes 2 and 4 noted "tool reserve: climb out for wood" at tick ~21,700 at (60, 14, -163) with 178 and 173 uses against a need of 186 (150 + 36), before their descent began; without the margin (need 150) neither climbs. Lane 4 died to a wolf on the surface (33,900); lane 2's ledger ends at 30,540. On dc5854f8, 2/8 noted the climb, both deep (y -54 and -19) and both after tick 49,000. The rest of the drop (on 9d36cb05 three bots ended "no progress" in escape, stairs and redig) is not traced to one merge here and may be the spread of 8 bots. The after arm carries #350 too, so the pair is like for like.

CI: run 49103233610, green on the head ac4a18e9 (main 0f6d352f merged in; request 771). All 19 cases as their files say; 172-water-ladder passes at 42,840, 168-arrow-jungle at 39,520.

Not verified / caveats:
- One world, one snapshot (typecraft): eight bots from one start.
- 4 of the 5 that entered died in the Nether (fire 48,660; wither skeletons 45,580 and 80,520; piglin 52,860): after entry: fx-nether's and fx-combat's walls, not this change's. No meat or Nether provisions are stocked by design; they ate to 20 before entry.
- Only the lean route changes; `lean = false` is untouched.
