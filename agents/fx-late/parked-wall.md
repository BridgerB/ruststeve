# Parked-angry wall (#225): parked, Dec 10 2026

Branch issue-fx-late-parked @ cbb603c8 (CI green 48455579918), PR body drafted in pr-parked.md, not shipped (director 9:13 PM: 0 firings is not proof).

Cause (read from race 48389611030 lane 6's ledger): five seal/reopen cycles of one parked angry enderman (7.4 to 8.5 off) used up the burrow-block cap (106+ mends), the site was given up (tick 33860), the pocket held `threat_hold_ticks` (1200), "pocket hold over: the hunt goes on" at 35060, then base tasks in the open; killed at 36300.

Fix tried: after a site is given up, hold the pocket `threat_rehold_ticks` (6000) longer while an angry one is within `threat_near` (16); note `pocket held again`. Unit test passes in CI.

Live evidence: none. The wall did not reproduce in any run: 8-lane race 48431208774 (0 parked seals), paired 4-lane arms 48450912837 / 48462159298 (0 events), and the paired 8-lane arms from the lane-6 prewall snapshot, main 48470380474 (6 kills, 0 deaths, no pocket events) and fix 48475193960 (0 firings of `pocket held again`, 0 deaths, 8 kills). Exact cases cut from the recording at checkpoints 24000 and 30000 pass on main (the sim's enderman does not stay angry as the real one did).

To resume: need a case where an enderman stays angry and parked 7 to 9 off with a given-up site (a sim fixture with a pinned angry enderman beyond reach would do), or a race that reaches the wall; then run the paired arms again.
