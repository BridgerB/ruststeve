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

## Last recorded failure

Race 50910130417 rs-l00-b00: "enter the portal at (126, -53, -626)" at tick 104,520 from (15, 6, -646); 200 ticks later at (17, 10, -675), 29 blocks along its route and farther from the portal in a straight line, "enter failed: NoProgress". 12 such walks on the four portal cells from 101,640 to 105,500; the cells refused, then idle (two bed digs) to the no-progress end at 127,400.
