# Loops that never leave a place: explore, log walks, pits (bot-failure #179, #174, #173)

Three signatures of the wide race 47626280828 (main d0f47a39, from spawn, `goal=race`, cap 72,000) end `no-progress` after 24,000 ticks in one place: "Bot stops at log: no progress in explore" (#179: typecraft 2, shore 1), "Bot stops at log: no progress in idle" (#174: badlands 5) and "Bot stops at gear: no progress in idle" (#173: 5 bots on 5 seeds). #174's cave bots are `docs/problems/wood-climb.md`; this file is the rest.

## Needs
- A wood explore gains new ground: never a leg to an end already reached, never the same leg into the sea again.
- A log whose walk loses its route again and again is let go, with its tree, until a relocation.
- A bot at the floor of a pit under the open sky, with no log and no leg with a way, gets out of it.
- Each new path writes its own ledger note, so its firings are counted.

## Risks
- Refusing a log area for good after three lost routes can refuse a tree a later route would reach; a relocation clears it, as for stalled areas.
- Skipping explored ends can leave no quarter with a leg; the choice then waits and relocates as before (the relocation's `explore_walk` keeps the same rule with shorter legs).
- The pit climb fires under the sky whenever a relocation has been tried and nothing has a way: on open ground where only the explore is blocked for a moment it costs one stairs task; before, the bot waited.

## Done (world terms)
On the issues' reproduce starts, before (main) against after, 8 bots an arm: fewer bots end `no-progress` at `in_world`/`log` (typecraft, badlands) and at gear (far-fortress, the `stone_pickaxe` snapshot of lane 2), the notes of each new path counted, and the stages reached not lower.

## The last recorded failures (race 47626280828)
- **#179, typecraft (lane 0) rs-l00-b07 and b08**: "explored to (28, 63, -67)" 9 and 8 times; between them ~60 walks to the logs of five trees ((13, 64..67, -111), (27, 70..72, -56), (18, 64, -143), (42, 70, -132), (35, 70, -136)), each "with a route" at the choice and failing `NoPath` 20 to 120 ticks in, every log cell tried three times, each area refused 600 ticks, the feet back where the same explore leg began.
- **#179, shore (lane 7) rs-l07-b11**: heading 270 walked into the sea 15 times ("explore toward (693, 62, -9)"), "escape: soaked, in water too long" after 600 ticks, swam back, took the same leg, to 33,280 ticks.
- **#174, badlands (lane 3) rs-l03-b00 and b11**: spawned at (-6, 58, 9) and (5, 58, -4); `why` at tick 400 (probe 47679719450) shows b00 in a terracotta canyon, open sky, walls four blocks and more over the feet on every side, water and the cave below. 0 walks, 452 `NoWay`, 32 relocations that never moved it. `wood_climb` (wood-climb.md) climbs only under rock.
- **#173, far-fortress (lane 2) rs-l02-b11**: walled itself into a five-cobblestone night hut at (61, 63, -55) at dusk (35,100); at dawn (47,100) every choice had no way, and it waited to 56,320. The hut's roof puts it under rock, so `wood_climb` (merged in #184, after this race) is the way out; the race below says whether it is enough. The other two #173 cases are not this: rs-l04-b03 starved to 0.1 health with nothing to eat, rs-l05-b12 failed 147 ladder routes `NoPath`.

## Cause (structural)
1. `wood_explore` aims 48 blocks along the heading from the feet and never looks at `Plan::explored`, which `explore_walk` already keeps for this reason (portal wall 3): feet brought back to one place give the same leg forever.
2. A water escape cuts an explore leg without counting it as a failed leg, so the heading never turns.
3. A `ToLog` walk failing `NoPath` refuses its area 600 ticks and never escalates; `NoProgress` does (`stalled_area`, wall 25). A route found at the choice and lost on the way is found again each time the refusal lapses.
4. The wood choice's only digging way out (`wood_climb`) requires rock overhead; a pit under the sky waits.

## The fix (branch fx-idle)
- `explore::wood_explore`: a leg ending within `EXPLORED_NEAR` (12) of an explored end is skipped and the heading turned, note "wood explore: <end> explored already".
- `Plan::always`: a water escape that cuts a `Task::Explore` turns the heading, note "explore leg into water: <target>".
- The `ToLog` failure: `NoPath` goes through `stalled_area` as `NoProgress` does; at the third failure within `AREA_RADIUS` the note "log area refused for good: <cell>".
- `Plan::wood_climb`: under the open sky, once `relocations > 0`, `stairs_to_surface_for` with `WOOD_PIT_WHY`.
- `Plan::wood_climb_flat` (the progress invariant on the wood explore): `wood_explore` counts legs begun with the farthest reach from the start no farther (`wood_flat`); at `WOOD_FLAT_LEGS` (8) a climb begins ("wood explore reach flat: climb out") and is held over the tasks (`wood_climb_from`) until the feet stand under the open sky `WOOD_CLIMB_RISE` (6) over its start ("wood climb out: done"), reason `WOOD_STUCK_WHY`. Race 47680673808's rs-l00-b06 in the canyon began 306 legs that each failed `NoPath` 0 to 20 ticks in, so the choice never reached `wood_climb`; a first try (70d18a8e: one stairs task on `explore_stuck`'s 4 legs within 8 blocks) fired once in race 47686128070, rs-l00-b03's next legs walked its 6 stairs back down, and its feet wandered 12 blocks so the count never filled again.
- Tests: `lane_seed::a_wood_explore_never_walks_to_an_end_already_reached`, `bank_tests::a_log_area_whose_walks_fail_three_times_is_refused_for_good`, the pit and flat-reach cases in `iron_search::shut_in_under_rock_with_no_log_the_wood_choice_climbs_to_the_sky` (probe 47692495165 green on c5ec767e).

## The judge (Dec 6; 1 lane of 8 bots an arm; before = main 688c29b7, after = this branch)

| signature, start | before (main) | after | the new paths' notes (after) |
|---|---|---|---|
| #174, badlands from spawn, cap 48,000 | 47686882771: **4/8** no-progress at `in_world` (explore); 2 gear cap, 2 deaths; 4/8 reached table or further | 47690383655 (c5ec767e): **0/8** at `in_world` (1 drowned at 6,260); 7/8 reached table or further, 1 gear, 3 stone_pickaxe caps | flat climb 2 begun, 1 done (y 37 to 56); log area for good 19; explored end 3; under-rock climb 4; pit 0 |
| #174, same, earlier head | | 47680673808 (948c1202): 2/8 at `in_world` (the canyon and the cave under it: legs failing in place, which c5ec767e answers) | |
| #179, typecraft from spawn | 47692506491: 0/8 at `log` | 47680671029 (948c1202): 0/8 at `log`; 2 defend no-progress at stone_pickaxe, 1 death | 0: the loop did not come up on either arm |
| #173, far-fortress stone_pickaxe snapshot (lane 2), cap 36,000 | 47686879931: 0/8 no-progress; 2 gear caps, 6 deaths (4 drowned) | 47681174829 (948c1202): 0/8 no-progress; 3 gear, 3 stone_pickaxe caps, 2 deaths | log area for good 2; pit 1; under-rock climb 26 |

- **#174 closes**: 4 of 8 to 0 of 8 on its own start, the funnel not lower (table or further 4 to 7), the climb's notes counted.
- **#179 stays open** (Part of): neither arm stopped at `log` on today's main, and the explore and walk paths fired only on badlands (explored end 3, log area for good 19), so its own loop is unproven by a race.
- **#173 stays open** (Part of): its snapshot did not stop at gear on either arm; the hut case it names is answered by #184's under-rock climb (26 notes in the after arm), unproven on that bot.

### The next wall (badlands, after the bots get out)
rs-l00-b03 and b04 of race 47690383655 ended no-progress at `table` (wooden pickaxe held, stone wanted): every stair refused "boxed … falling block over" the four cells at y 62 (sand over rooted dirt at (-235, 61, -142)), and the choice idled. No issue yet; it is the stone search's, not the wood's.
