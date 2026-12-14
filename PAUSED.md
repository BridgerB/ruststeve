# PAUSED Dec 13, 2026, 7:30 PM Denver (weekly usage limit)

Stopped: the cc-cloud Worker's crons (wrangler.jsonc "crons": [], the old list is in the comment above it), hal's tracker loop (tracker-loop.sh), every queued scheduler request (22), the three fleet runs in progress (fx-ready probe 49197554269, sprint 49197094707, wide 49193300829). Agents are idle between turns; nothing wakes them.

## Where the road stood
0 wins from spawn; furthest 7 blaze rods. 1 PM sprint (49163899699): 31% in the Nether (17% at 3 AM), 8% at a fortress. Worst step Supplies for the Nether, step success 50%.
Merged today on the Nether wall: cast-first #455, no remakes #473, descent reserve #475 (7 PM sprint never ran with all three).
The wall: bots spend ~30,000 ticks after the kit tunnelling for lava (director/sprint-49131515250.md).

## Each agent's item at the pause (agents/<name>/now.txt has the detail)
- fx-gear: guarded cast resume (wall 5), probe 980; then the bank trip.
- fx-ready: carry 6 cast logs, no climb for wood after the kit (issue-167-kit-wood), probe 979.
- fx-combat: #168 line break, passes fx-gear's l5 case in the sim; BEFORE #970 to request again.
- fx-stall: #186 shelter dig-down fires in the sim; AFTER race to request again vs BEFORE 881.
- fx-nether: #217 pair 917/918 to request again.
- repro-case: next #187. ops: cases build (probe 940).
- fx-late, fx-end, fx-eyes: late game, deliberately last.

## To resume
1. cc-cloud: restore the crons in wrangler.jsonc, `pnpm wrangler deploy`.
2. hal: `nohup bash -c 'while true; do /storage/Developer/rs-agents/tracker-loop.sh; sleep 300; done' &` (as before).
3. Message each agent: "Resumed: requeue your item's runs (the queue was emptied at the pause) and continue from your HANDOFF."
4. First number to read: the next sprint, the first with #455, #473 and #475 together.
