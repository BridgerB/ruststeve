## The eye throw gets out from under a roof or a canopy (all off)

### What ships

Nothing changes behaviour as merged: `[eyes] roof_digs = 0`, `open_dry = false` and `cap_needs_fix = false` keep the throws as they are on main.

With `roof_digs` over 0, a due throw that waits on the open sky by day, with the feet at `roof_min_y` or over it:

- digs the lowest block over the head within 3 (never a tree), `roof_digs` in a run at most;
- with nothing to dig, walks to open sky: each point is asked for a route first, a point with no route does not spend a walk, and no point is tried twice between two wait notes (`open_side_untried`);
- after a throw is made, the next throw has its walks, roof digs and tried points back (`throw_resets`, note `eye throw: the walks and roof digs begin again`);
- with no side a way out (a search that runs out of ground is no way out, `walk_out`), digs one wall block toward the most open side, 8 a throw at most (note `eye throw N: shut in, a wall dug`).

`open_dry` ranks a dry point over one in water for the first throw's walk. `cap_needs_fix` lets `max_throws` end the throws only once a fix is held.

### Evidence (race copies with the switches on, 1 bot a lane; never this head as merged)

- Off, main, race 50520294133 (jungle overworld snapshot, 5 lanes): 5 of 5 bots ended the way home inside their night hut, noted "eye throw 1 (first) waits (no open sky over the feet)" 40 times each and threw no eye.
- On, race 50630698473 (same snapshot, 3 lanes, copy 001e18c8): 3 of 3 threw eye 1 at 20,240 to 20,920 after 12 walks each, each with the note "the walks and roof digs begin again"; 2 of 3 went on to throw 2 and 1 reached the fix.
- On, race 50618470417 lane 0: out from under the canopy after 12 walks and 2 roof digs, eye 1 at 19,740, eye 2 at 21,980.
- `open_dry` with `cap_needs_fix`: 4 of 4 bots held a fix against 2 of 4 without (the Dec 19 pair on this snapshot).
- Unit tests in `crates/plan/tests/eyes_drop.rs` for each pure function; probes 50627816969 and earlier green; CI on this head.

### Unverified

- The shut-in dig (`a wall dug`) has only its unit test: in the one race that carried it (50630698473) no bot was shut in, so it fired 0 times.
- The copies ran with `open_walks_max = 12`; main has 4. The 3 of 3 above needed all 12 walks, so with 4 the walk alone may not get out from under a jungle canopy. That number is not changed here.
- One world for the throws (jungle). Mountain-portal bots start under open sky and do not exercise the roof rule.
- The walk to open ground can end in a river: race 50630698473 lane 1 was sent to a seagrass cell and stood there to the end. That is a separate branch (`issue-overland-wet-plants`) and covers only the overland leg's walk so far.
- No paired on/off race at 8 bots an arm: the switches stay off until one is run.
