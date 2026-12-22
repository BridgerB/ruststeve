fix(plan): an animal whose hunt the water escape keeps cutting is refused

Part of #535

## What changed

When `escape-water` cuts a hunt, the planner counts it for that animal (`hunt::water_cut`, `Plan.hunt_water_cut`). At `config/goals.toml` `[survival]` `hunt_water_cuts = 3` cuts in a row of one animal it joins `refused_prey`, as a failed hunt's animal does, with the note "hunt refused: cut by the water escape, animal <id>". 0 turns it off. Another animal's cut starts the count again.

## Why

Arm D's run 51085590677 rs-l02-b00 (ready, food 20, nothing edible held) began "hunt Pig 1616" 119 times; 118 were cut by "escape-water (trapped in water; cut hunt)" within 20 to 60 ticks, from 30,440 to the no-progress stop at 54,560. A cut hunt is not a failed one, so nothing refused the pig and the next choice began the same hunt the tick the bot was out of the water. Stairs, digs, walks to a block and explore legs cut by the water escape already refuse or turn; the hunt did not.

## Evidence

- Probe run 51116532994 on 8851165c (before main with #542 was merged in; the merge's conflicts were the two switches side by side in config/goals.toml and make.rs, both kept): clippy on plan and world and the plan tests, with `crates/plan/tests/hunt_water.rs` (the third cut in a row refuses; another animal starts the count again; 0 never refuses; the file has it on): success.
- Full CI on the head 9dd84bf1: run 51121905985, success.

## Not verified

- No race has fired "hunt refused: cut by the water escape"; its count in the next race that has it is the evidence. One bot of the 48 in arms A to D showed the loop.
- The unit tests cover the counter; the planner's few lines at the escape's start have none of their own.
- A refused animal stays refused for the bot's life, as every `refused_prey` entry does.
