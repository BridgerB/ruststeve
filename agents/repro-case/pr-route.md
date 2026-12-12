Part of #172 (a case holds its bot to the route it ran; exact cases for #186 escape and #218 spawner with no food)

**Cause.** Main compiles the lean route in (config/route.toml, the default since Dec 11). An exact case cut from a recording made before that is a bot on the current route (armour and a sword before the portal), but the sim gave it the lean plan at the cut: #186's case took "gear-lean" rows (two furnaces "toward gear-lean" 1,560 ticks after the cut) and passed with "reached iron_kit"; #168's passed with "reached gear" (probe 48960082594). The bots never met their walls because they were no longer the recorded bots. Every case from a pre-lean recording is exposed to this.

**Change.**
- `World::route_current` (serde default false) and `World::lean_route()`: the four readers of the compiled switch ask the world (crates/plan/src/lib.rs: the lean note, the gear row, `geared`; crates/world/src/stage.rs: `Stage::Gear`). A live bot and every existing test are unchanged: the field is false unless a case sets it.
- `Meta::route` in case.toml (`route = "current"`; absent means the compiled switch), set by `replay case --route current`, applied in the run's prepare hook before the first planner step.
- Cases: `cases/186-escape-noprogress` (rs-l04-b09, race 48815558272, cut 24,000, recorded stop 26,580) and `cases/218-rods-idle` (rs-l05-b01, race 48481289227, cut 144,000, recorded stop 145,440, no food held), both route current, status fails.

**Test.** `a_world_held_to_the_current_route_gears_by_the_armour_whatever_the_switch` (crates/plan/tests/route_case.rs).

**Evidence.** Probe 48963005743 on bd4cc077 (the code; a78ce0d0 adds only the two case directories): the unit test passes; `case 186-escape-noprogress (#186): Stopped { at: 49920, why: "no progress for 24000 ticks", task: "escape" }` (stall from 25,920; before the change: Passed "reached iron_kit"); `case 218-rods-idle (#218): Stopped { at: 171080, why: "no progress for 24000 ticks", task: "idle" }` (stall from 147,080); hal's cut of #167 with the route line also stops (72,820, "no progress for 1440 ticks"). The #186 sim ledger shows the live bot's own loop: "stairs up toward the surface" fails on Water, escape-water, out, again.

**Unverified.** No CI on this branch: main is red (lint, test, two #342 cases), so it was not asked; clippy has not run on the change. The two cases were run before their `signature` lines were filled in by hand (metadata only). #168's case still passes from its 14,400 cut (first divergence at 15,500, a creeper retreat); cuts nearer the death are in probe request 451 and are not part of this PR. The existing cases on main carry no route line and keep running under the compiled switch.
