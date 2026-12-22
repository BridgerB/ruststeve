# fix(plan): a found route walked into a lit portal is not failed on straight distance

Branch `issue-lit-portal-dig` (e38f7ee3, main 611582ca merged in). Draft: not opened; waits for the director's go and for ci.yml request 2241.

## What changed

- `plan::walk::waypoint_is_progress(far, by_route, route)`: the one rule for when a waypoint reached resets the progress invariant's clock: on a found route, for a far walk (as before) or a walk with `More::by_route` (new).
- The portal step's walk into a lit portal (`Plan::nether_task`, `Task::Enter`) sets `by_route` from `config/route.toml` `enter_by_route`; its note then reads "enter the portal at …: a lit portal seen; a route of N waypoints, each one reached is progress". The walk's deadline still bounds it.
- `enter_by_route = true` (on), after the firing run below.
- `docs/problems/portal-return.md` (the wall, the firing run), brain `walk-and-watchdog.md`.

## Evidence

- The wall: race 50910130417 rs-l00-b00 (food pair ON, lane 5 world) lit its portal at (126, -53, -626), climbed out for a log 110 blocks off, and failed 12 walks back, each with a found route, each `NoProgress` after 200 ticks (29 blocks along a route that leads away first); idle to its no-progress end with 32 cooked pieces held.
- Probe 2214 (run 50938595690, d27f496e): clippy plan + world, plan tests, brain-check green.
- Firing run 50942079013 (442f5d9e = the branch with the switch on; 4 lone bots from that bot's own stuck snapshot, cap 24,000): the note in 4 of 4 bots, 9 times; 3 of 4 through the portal (ticks 3,020, 3,100, 6,040) on routes of 286, 290 and 65 waypoints.

## What still failed in the firing run

- Lanes 2 and 3: two `NoProgress` each in the first 800 ticks, no waypoint reached in 200 ticks from the pit at (15, 5, -651); through on the third walk.
- Lane 0: the first walk (290 waypoints) ended on its `Deadline` after 1,580 ticks; the second went through.
- Lane 1 never began the walk: stairs toward a log at (-98, 74, -671) to the cap. A different wall (the nether kit's wood sought from the portal's depth), not this fix's.

## Unverified

- One world, one snapshot. No pair; both arms of any pair have this wall.
- ci.yml on e38f7ee3: request 2241.
