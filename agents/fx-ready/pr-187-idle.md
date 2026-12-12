fix: #187's exact case passes with the #258 kit fix (case 187-idle flipped to passes)

What: this branch is issue-258-reserve (the kit counts only a begun, non-climbing, non-rising task; idle notes) plus `cases/187-idle` (the exact sim case cut from rs-l03-b09 of race 48481289227, stop at 112,840, status "fails" then "passes") and the ci.yml test timeout 80 (the same hunk as branch issue-ci-timeout; a no-op once that lands). No new planner code beyond #258's.

Why: #187 (ready, no progress in idle, 135 bots): a bot deep in deepslate with no pickaxe, 2 sticks, no planks, 128 furnaces idles to the limit because the kit is given up while it climbs. It is the #258 family. With #258's fix the exact case gets past: "Passed { at: 136840, why: alive and moving 6000 ticks past the stop }" (CI 48736950707), where on c7706cc2 (without it) the case stopped as the bot did (CI 48720240788).

Proof:
- Exact sim case: stops without the fix (48720240788), passes with it (48736950707); CI 48777465105 green on 8b9bce52 with the case at status "passes".
- Live prewall race (race-48481289227 rs-l00-b11, seed fresh-982808220582136109, 8x1, cap 15,600): after (48787830668, 8b9bce5): 8/8 end at the cap, none in no-progress idle. Before (main, 48833347609): 8/8 end at the cap, none in no-progress idle (lanes 3 and 6 are in an idle task at the cap, "12 tasks failed in a row" and a refused block). So this arm pair is level and does not discriminate: the idle stop does not reproduce on that prewall snapshot on main.

Unverified: the live pair is level (0 idle stops either side); the only proof of the fix on #187 is the exact sim case. Stage reached is gear in all 16 bots; no bot gets past the climb to ready in 15,600 ticks. So this is Part of #187, not Closes; it needs #258's branch merged first (it contains those commits).
