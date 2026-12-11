## Cases are cut with 8 columns round the body, not 4

A bot that walked past the held 9 by 9 columns met air where the server had blocks, and its planner chose differently from there. #322's exact case (rs-l02-b09, race 48258574611 lane 2, cut 22800, stop 26340) followed the real ledger task for task to tick 23960 at radius 4, where the real walk to the log at (75,72,5) fails NoPath and the sim planned stairs.

Evidence (probe 48810959546, the same case cut at radius 4, 8 and 12 on the same code): radius 4 first diverges at 23960; radius 8 matches the NoPath and the next explore target, and first diverges at 25220 (the real bot's explore ends in "defend Creeper" at 25220, the sim's 40 ticks later: the late creeper is seen a little late); radius 12 gains nothing more. Case size: 0.8 MB at 4, 1.9 MB at 8, 2.2 MB at 12. The `--radius` flag still overrides; cases already cut keep their own columns.

Part of #172. The case is not yet replaying its stop (the next gap is the creeper's sight timing at 25220); this moves its first divergence 1,260 ticks later. No unit test: the constant only sets what `replay case` keeps.
