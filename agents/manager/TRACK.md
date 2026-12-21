# The track (manager, Dec 21 2026, after the audit)

The goal: a bot that wins from spawn on a world it has never seen. The measure that matters now: bots from spawn holding 7 blaze rods. It has been 0 since the lean route (Dec 12).

## What the audit found
- From spawn, three days flat: in the Nether about 40 of 84, fortress about 19, spawner 7, rods 0.
- The bot enters the Nether with a stone sword, no armour and 0 to 3 food. It cannot heal. Nether > fortress 13%, fortress > spawner 22%, spawner > rods_7 0 of 76 lone bots on 12 worlds (70 of the endings: killed by a blaze).
- One race had the answer: a real spawner arrival plus 32 cooked beef went 4 of 6 to 7 rods (race 50514437307); real arrivals 0 of 8. Shields were not the difference.
- The manager let one worker spread over legs no from-spawn bot reaches (stronghold, pearls) and judged by the Nether bar, which is what stripped food and armour out.

## The rules of the track
1. One leg at a time, in game order, at the first leg where from-spawn bots die. Now: everything from the portal kit to 7 rods. No work on pearls, the stronghold or the End until from-spawn bots hold rods.
2. Provision before tactics: what the bot carries into a leg (food, armour, weapon, blocks) is measured first with practice kits on real snapshots (`start=dev-spawner-fed` or `dev-fed-armour` with `snapshot=`), then the overworld is made to deliver it.
3. The bar is rods from spawn, not the Nether bar. An arm that enters the Nether less often and gets rods wins.
4. Experiments: 12 or more bots an arm on 3 worlds, on against off on the same snapshots. "It fires, the leg did not move" is a drop, and the code is deleted, not parked.
5. A proven change goes ON in main the same day. Off in main is a step of hours, never a resting place.
6. Functional rules as before: a pure function over a view, thresholds in config, a ledger note on every new path.

## The item now (lead)
The bot enters the Nether holding at least 32 cooked food, as a gate of the portal step: animals killed where seen through the overworld legs, cooked in the furnace the kit already makes. Proof from real iron_kit snapshots onward to rods_7.

## In flight (manager)
Kit-worth races: the three Nether legs from real snapshots on two fresh worlds, 4 lone bots each, arms plain / fed / fed + iron armour. Requests are listed in /storage/Developer/rs-agents/kits-sent.tsv on hal; results go into agents/lead/director.md as a table.
