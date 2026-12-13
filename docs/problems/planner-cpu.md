# Problem: the planner's CPU per tick, counted only while it works

**Status: open** (found Dec 13, 2026, by ops while making the walk job faster). Budget ruled Dec 13 (Bridger's option 3, via the director): runs end at their aim, and `[budget]` is now the measured cost with room for a slower runner (mean 2,000 µs, p99 150,000 µs). This page is the record that the cost is high; the planner's cost is its owner's to fix, and the budget should come down as it does.

The walk job's three landing measures (`simrace --landings-file`, ci.yml `walk`) check the planner's step against `config/race.toml`'s `[budget]`: mean 500 µs, p99 5,000 µs per tick. Every run passes on main. It passes because each landing ticks on to the cap after its aim is met, and those ticks cost almost nothing.

## What was measured
Branch `issue-ops-walk-early` (679da928, not merged) ends a landing's run once the plan has `reached` or `met` its aim. In CI 49083225471 every outcome line was identical to main's CI 49073972097 (199/200 in all three measures, same failures, same landings not reached), and only the CPU line changed:

| measure | main: mean / p99 / ticks | aim-only: mean / p99 / ticks | planner CPU total |
|---|---|---|---|
| walk (`log:30`, 3,000 ticks) | 58 / 136 / 691,360 | 565 / 385 / 99,627 | 40 s / 56 s |
| kit (`table`, 6,000) | 78 / 106 / 1,387,360 | 1,056 / 8,065 / 138,224 | 108 s / 146 s |
| stone (`stone-tools` from the `table` start, 12,000) | 113 / 57 / 2,779,360 | 1,428 / 103,553 / 254,378 | 314 s / 363 s |

86% (walk), 90% (kit) and 91% (stone) of the ticks counted on main come after the aim. Over the ticks that walk to the aim the planner is over the budget in all three, the worst being the stone-tools path: p99 104 ms, max 557 ms.

## What the bot needs
A planner step that fits the budget while it is working toward its aim, or a budget that says what it is meant to bound (Bridger's number).

## Risks
- A real race does not idle after an aim: the next stage begins, so the working-tick cost is the one the race pays (a slow tick is a late reply to the server).
- Wall-clock timing on a shared 4-core runner varies by about 20% between runs (113 against 135 µs mean on the same work).

## Done, in world terms
The stone measure, counted only over the ticks before each landing's aim, passes `config/race.toml`'s budget (or a budget Bridger sets for it).

## The last recorded failure
CI 49083225471 on 679da928: stone measure mean 1,428 µs, p99 103,553 µs over 254,378 ticks: FAIL.
