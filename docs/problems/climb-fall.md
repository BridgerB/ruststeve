# Climb fall: the same vine climbed to death (#196)

Owner: fx-stall. Signature: `stone_pickaxe|death|death.fell.accident.vines` (band stall), jungle.

## Needs

A bot on a jungle seed gets its logs from trunks it can reach. A trunk whose only way up is a vine climb is worth one try; a fall off it is not tried again.

## Risks

Every fall costs 3 to 4 health. A bot that climbs the same trunk after each fall walks itself to death, which is a death as a plan (AGENTS.md section 6).

## Done (in world terms)

No bot climbs toward a log it has fallen from. The issue's reproduce snapshot (`race-47695350599/snapshot-table-...-lane-3`, jungle, 8 bots) shows no `death.fell.accident.vines`.

## The last recorded failure

Race 47695350599 (main ddd805f4), lane 3, jungle:

- `rs-l03-b09`: walk-to-log "route climbs (12 cells of 14; Found)" up the vines at (59, 66, -133), the walk done, the dig of (60, 80, -132) from the vine's top; a fall hit 40 ticks into the dig (health 5.3), eat, the same walk and dig again (fall, 1.6), a walk that climbs again (falls at 5460, 5560, 5640), the same dig again: dead at 5860.
- `rs-l03-b10`: walk-to-log on a climb route to (39, 70..71, -45) failed NoProgress hanging within reach, so the walk-short rule dug from the vine; falls at 2220, 2320, 2420 (dig), 3140 (walk), 3260 (dig), 3960, 4060 (walk): dead at 4180 in the next dig.

## Cause

Nothing linked a fall to the target that caused it. A climb walk ended Done or NoProgress hanging on the vine, the dig after it held no keys (`Dig::step` sends default controls, so the body does not hold on the vine), the bot fell, the dig or walk failed, and the target was refused only `FAILURE_MEMORY_TICKS` (600): the next choice took the same trunk, its next log, or the same log after the refusal ran out.

## Fix

`Plan::climb_fall` (crates/plan/src/iron.rs), run every tick before the task: a fall hit within `CLIMB_FALL_TICKS` (400) of a log walk on a route that climbs, while the task is that walk or a dig of a log, ends the task and puts the log's area (`AREA_RADIUS`) in `dangers` for the run (a relocation clears refused areas, not dangers). Ledger note `climb fell: log area refused for good`; counted in `IronCounts::climb_falls`. Test: `iron_search::a_fall_from_a_logs_climb_refuses_its_area_for_the_run`.

Not changed: the dig still holds no sneak on a vine. That would keep the body on the vine, but whether the falls were the body sliding off or the vine breaking with the log it hung on is not read yet.

## Second wall: the same trunk higher up, and climbs at danger health

Race 47809865200 (this branch at 0d19f750, jungle from spawn, 8 bots): two vine deaths. `rs-l00-b01` fell at (25, 59, -40), the rule refused a sphere of `AREA_RADIUS` round that log, and the bot then walked and climbed to the same trunk's logs at (25, 66..75, -40), over the sphere: two more falls, to 3.2 health, and a last climb at 3.2 that killed it. `rs-l00-b02` fell once from an explore's climb up a tall jungle tree (a partial route of 20 climbed cells toward a log at y 86) and died of the one fall.

Fixes: the refusal is the trunk's column (`IronSearch::fall_columns`, `AREA_RADIUS` on the plane at any height, checked in `Plan::refused_now`), and the log choice takes no walk whose route climbs at or under `danger_health` (note `log climb refused: danger health`). An explore's climb is not covered yet: b02's one fall killed it from full climb height.
