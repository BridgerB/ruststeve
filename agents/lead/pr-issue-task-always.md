A task is always chosen: when the planner would idle or keep failing, a fixed ladder of rungs picks something that changes the world. Shipped OFF (`config/always.toml enabled = false`, `config/food.toml [night] dig_with_tools = false`), per the director (Dec 18 11:00 AM): 5 of 10 stuck cases past their wall is enough to merge it off and keep proving.

Why: sprint 50241337631 (Dec 18 1 AM) and 50291155715 (5 AM) both had "no progress in idle" as the top single signature before the Nether (12 and 7 bots). The 12 stuck cases replayed exactly from their stuck snapshots: 11 reproduce on main. Replan probes 1064 and 1067: a fresh planner on the same world acts in 5 of 12, so part of the stuck state is the planner's own memory; the other 7 are bound by the world (gravel, water, lava beside, a peak with no floor, no food).

What changed (crates/plan):
- `plan::always` (new): `AlwaysView`, the pure `choose(view, rules) -> Rung` over a fixed ladder: forget and re-plan, eat, forage (the explored ring forgotten), dig falling, seal fluid, shelter, dig out, dig down, wait. Each rung that fires `rung_tries` times rests `rung_rest_ticks`. A night's shelter being made or held leaves only eat or wait.
- `Plan::always_gate`, called once after the boat gate in the planner's tick: due when the choice is Idle `idle_choices` times in a row or `failed_tasks` tasks failed in a row. Every firing is noted `always: <rung>` (the wait at most once in IDLE_NOTE_TICKS).
- `Plan::forget_and_replan`: a fresh planner for the same aim and tables, keeping the unwritten ledger and its counters, the acts, the ladder's counts, and the stash, structures, recovery and beds.
- `Plan::seal_fluid`: home_seal's click (a filler on a solid face beside the fluid column's top).
- `night::tool_diggable`, `night::dig_tools`: the night's dig-in counts the held pickaxes and shovels (behind `dig_with_tools`); case 1053 stood all night on granite with an iron pickaxe, "does not dig by hand".
- `Plan::always_rungs` (serde default) holds the ladder's counts.

Evidence (switch-on copy `issue-task-always-on`, never merged; exact replays of the stuck snapshots, cap 12,000):
- Past their wall: 1073 l00-b12 lava box (down its own stairs, 11 blocks lower), 1074 l01-b12 gravel box (dig falling, then 3 logs and the descent), 1076 l04-b00 water bank (water bucket filled), 1077 l01-b04 (forage, 5 rabbits, a stone pickaxe, 140 blocks on), 1082 l03-b11 (one forget, then crafts and stairs 34 blocks down).
- Not yet: three peaks with no floor (1078, 1079, 1081; dig down added after them, redos 1092, 1093, 1095 running), 1075 made worse at night (fixed: night hold; redo 1088 running), 1080 (no tool, no food, under rock), 1083 inconclusive (a night wait the 4,800-tick case cut short).
- Tests: `cargo test -p plan always` 11/11 and clippy on 30163ca0 (probe 50352718037); all plan tests (1,409) with the switch off on 28035a9c (probe 50324932309).

Unverified: the whole rule at sprint scale (race 1096: the switch-on copy on the 9 AM sprint's 6 worlds, 14 bots, cap 288,000, paired with sprint 50340631747); whether the forget's fresh planner drops something a later stage needs (only the stash, structures, recovery and beds are kept).
