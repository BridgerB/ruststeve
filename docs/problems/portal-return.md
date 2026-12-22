# The way back to a lit portal

A bot that has lit its portal and then left it (for a log, for the nether kit's wood) has to walk back. In the food pair's ON race 50910130417 (lane 5 world, commit 96d05b4e) rs-l00-b00 held 32 cooked pieces, lit its portal at (126, -53, -626), climbed out for a log to (16, 5, -648), 110 blocks off and 58 up, and never got back in.

## Needs

- A walk into a lit portal that has a found route and is walking it is not failed for the straight distance growing.
- The walk is still bounded (its deadline; a route that stops being found).

## Risks

- A waypoint counted as progress on every walk broke the overworld's log walk (probe 45351964250), which is why only far walks had it. This is asked for by the portal's own walk only (`More::by_route`), behind `config/route.toml` `enter_by_route`.
- One bot, one world: the fix is judged from that bot's own snapshot first.

## Done, in world terms

From rs-l00-b00's snapshot before the wall, a bot walks back to its lit portal and the Nether stage is reached; the ledger's "enter the portal at … each one reached is progress" notes are counted, and "enter failed: NoProgress" is not the end.

## Firing run

Race 50942079013 (442f5d9e, `enter_by_route = true`, 4 lone bots from rs-l00-b00's stuck snapshot of race 50910130417, cap 24,000): the note "each one reached is progress" in 4 of 4 bots, 9 times; 3 of 4 through the portal (ticks 3,020, 3,100 and 6,040), on routes of 286, 290 and 65 waypoints walked for 1,820, 1,920 and 480 ticks. What still failed: lanes 2 and 3 each failed `NoProgress` twice in their first 800 ticks, standing in the pit at (15, 5, -651) with no waypoint reached in 200 ticks, and went through on the third walk after a log was dug; lane 0's first walk of 290 waypoints ended on its `Deadline` after 1,580 ticks and its second went through. Lane 1 never began the walk: after the note at tick 2,340 it cut stairs toward a log at (-98, 74, -671) to the cap, a different wall (the nether kit's wood from the portal's depth), not this one.

## Last recorded failure

Race 50910130417 rs-l00-b00: "enter the portal at (126, -53, -626)" at tick 104,520 from (15, 6, -646); 200 ticks later at (17, 10, -675), 29 blocks along its route and farther from the portal in a straight line, "enter failed: NoProgress". 12 such walks on the four portal cells from 101,640 to 105,500; the cells refused, then idle (two bed digs) to the no-progress end at 127,400.
