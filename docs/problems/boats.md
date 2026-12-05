# Boats (issue 73)

## Needs
- Water wider than a threshold is crossed in a boat instead of walked around, bridged or swum: a boat paddles 0.4 blocks a tick (8 a second) against a sprint's 5.6, and costs 5 planks.

## Risks
- The server checks each reported pose for speed and for collision with the hull, and puts the boat back ("moved wrongly"): the hull's collisions are the part that must be right.
- The rider dismounts where the server says (`getDismountLocationForPassenger`): beside the hull when the cell is dry and free, else on the hull's top, over water.
- Not modelled: flowing water's push on the hull, a boat under water ejecting its rider (60 ticks), the boat's own yaw at `add_entity` (the decoder does not read it, so a boat found, not placed, starts at the bot's yaw).

## Done (in world terms)
- Parity rows: board, paddle 20 blocks straight, turn, dismount on a bank, pick the boat up.
- Unit tests: a route across a lake takes the boat when one is held; refused with no boat and no wood.
- On the ocean seeds, the overworld leg's median ticks are lower than on the commit before, pooled over two 8-lane races.

## Measured (probes 46961730374 and 46977428739, `javap -c -p -constants` of the 26.1.2 client jar)
Every number is in `config/boat.toml` with its class and method.
- A boat's hull is 1.375 wide and 0.5625 high; the rider sits a third of the height up, less 0.6 (the parity board row checks the 0.6).
- In water: velocity x 0.9, lift (surface - bottom) / height; forward adds 0.04, so 0.4 a tick at rest of the climb.
- Boarding: the server teleports the rider to the seat, then `set_passengers`. Leaving: shift, judged by the server.
- A blow adds 10 a point of damage, which falls 1 a tick; over 40 breaks it into its item.

## What changed (73a)
- `physics::boat`, `config/boat.toml`; protocol `MoveVehicle` (both ways), `PaddleBoat`, `MovePlayerRot`; `world` riding state (`Riding`, `boarded`, `boat_corrections`); `sim::boat`; script `boat:` and rows `p06-boat-*`.

## The trip (73b)

`plan::boat_trip::Trip`, run as `Task::Boat`. Overland starts one where it would turn for an ocean (`wet >= ocean_wide`) when a boat is held and `crossing` sees land before the water and after it within `CROSS_REACH` (128, about the loaded view); with no boat, or no far shore seen, it turns as before. Phases: walk to the shore cell, look at the water surface (one tick), use the boat, interact with the boat seen near the water cell, paddle (forward; the left or right key while the hull is more than 6 degrees off the bearing to the far shore, turning in place past 60), shift to leave when the hull presses a bank for 3 ticks, within 3 blocks of the far point, or after 100 ticks with less than 4 blocks gained, then a blow every 6 ticks until the boat breaks and a walk onto its item. Every phase change writes a `boat:` ledger note; the start writes `overland ocean ahead: ... by boat`, the end `boat: trip ended <End>`.

Unit tests: `crates/plan/tests/boat_trip.rs` (the crossing scan, no boat no trip, look then use then board then paddle). Not yet judged in a race.

Unit tests green on probe 47005809115 (bdd8ecea): the 4 trip tests and the 24 of `overland_stronghold.rs`, `an_ocean_is_gone_round` included (no boat, no wood: the turn as before).

## Not judged in a race, and why

The overland runs only after the eyes give a fix, near the end of a run. The one real snapshot at that stage (`snapshot-overworld` of race 45783611857, the frontier world) has no ocean on its way east (`[overland] around = []`), so a race from it never reaches the new code. The ocean seeds (`cold`, `shore`) have no snapshot past the Nether, and a race from their spawn does not reach the overland within a lane's hours. The next attempt needs a real `snapshot-overworld` on an ocean seed whose eyes' bearing crosses 64 or more of water (a relay from spawn on `cold` or `shore` with `snapshot_at` the `overworld` stage), then two 8-lane races from it, the commit before against this one, judged on the overland's ticks and the count of "boat: trip ended Across".

## 73c: the boat where the swimming is

**Why 73b never fired:** it lived only in the overland, which runs after the eyes, at the end of a run; no ocean seed gets there. But routes swim from the first minute on watery worlds. Over every local ledger of the fleet's races (Dec 2), 679 planned routes swam a run of 24 or more cells and 281 swam 48 or more (`walk: route through water (W cells waded, S swum of N)`); on `shore` (race 46946316924) walks to logs and explore legs swam up to 37.

**Approach 1 (this branch, `plan::boat_leg`):** every task the planner chooses passes `Plan::boat_gate` after the reserve gate. A task with a walk whose route's longest swum run (`Walk::swim_run`) is `[boats] min_swim` (24) or more becomes `Task::Boat` over that run with a boat held: the node before the run is the shore, its first cell the water, the first node after it the far side; across, the planner chooses again from there. With no boat, a pickaxe held and wood, the gate makes one (the overland's `boat_craft`: planks, a table, the boat), up to `crafts_max` 12 craft tasks a run. A failed trip refuses water within 8 of it, and `fails_max` 4 failures end the gate for the run. `[boats] enabled = false` turns the gate and the overland's boat off: the paired arm.

**Counted:** `boat leg N`, `boat craft N`, `boat leg refused`, and each trip's `boat: ashore ... afloat T ticks over D blocks, S a tick (a sprint 0.2806)` and `boat: trip ended <End>`.

**Judge (to run):** races from spawn or real snapshots on `shore`, `cold` and a third watery seed, ON against OFF (the same commit with `[boats] enabled = false`), 8 or more bots an arm a world: trips across and their speed afloat against a sprint, the swum cells and ticks in water per bot, and the funnel (log, table, stone pickaxe, gear) no worse.

**Approach 1, judged (Dec 3):** shore ON 47056481986 (84f33b7) against OFF 47056520023 (7cdeccd), 14 bots each from spawn, cap 30,000: the gate fired 0 times. Every route swimming 24 or more came before the first log (no wood) or before the first pickaxe (the gate waited for one). Funnel: log 11/14 against 13/14, stone pickaxe 11 against 12, gear 2 against 2. A dev-boat race (47066508991, shore, a boat at spawn, development only, never evidence) ran the trip on a real server: 4 Across, 1 AcrossNoBoat, 3 NoStart ("no boat seen after 3 uses"); afloat 0.27 to 0.35 a tick over 18 to 31 blocks, against the escape's swims at 0.05 to 0.10.

## 73d: the overworld leg on the ocean seeds (Dec 5)

**Where water costs ticks** (81c's spawn races of all 12 seeds, 14 bots a seed an arm, cap 72,000: 47442523315, 47466142276, 47484552129, 47493236587 and their revive=false pairs 47455086262, 47475764877, 47493233902, 47493239148; scripts in the fleet's notes):
- No bot reached the Nether by 72,000 on any seed, so a spawn-to-Nether median is censored on every world.
- **The open-water trap** is the biggest cost: a water escape with no bank within 16 and no wall to notch rose and trod water in place (`escape.rs`, "nowhere yet": forward off in water) for the rest of the run. Bots stuck so to the run's end: near-wreck 7 and 5 of 14, jungle 6 and 3, near-village 2 and 2, cold 1 and 2. Every one began with an explore leg or a walk to a log routed through 30 to 77 swum cells, cut by the soak trap 600 ticks in.
- Long swims (24 or more cells) by stage: mostly before the first log or between the log and the first pickaxe (jungle 9 and 4, shore 12 and 14, near-wreck 4 and 16); after a pickaxe 0 to 7 a seed. Jungle bots before a pickaxe held 44 to 52 planks' worth of wood and a table.

**Changes:**
1. `escape::far_bank`: no bank within 16 and no notch, the nearest standable dry cell within 64 (an explore leg's reach) is swum to; none, the body swims on. The report counts "far banks" and "swum on". Test `far_out_in_open_water_the_escape_swims_to_the_far_bank` (36 blocks out in an open lake).
2. `boat_leg::spare_for_boat`: before a pickaxe, the gate makes the boat from wood over the first tools' 9 planks (5 with a table) plus the boat's 5. Test `before_a_pickaxe_only_spare_wood_makes_a_boat`.
3. `boat_trip::place_cell`: the boat goes on the first water cell toward the far side (up to 3 on, within reach) whose 1.375-wide hull clears every solid block; on a level bank the first water cell collides, and `BoatItem.use` refuses it. Test `the_boat_goes_where_its_hull_is_clear_of_the_bank`.
4. `BoatState::pending`: once the gate begins a boat's crafts, each next choice takes the chain's next step first (race 47553752517: the table placed for the boat was dug again, "take the table along", eight times). And `boat_craft` crafts only at a table within `arrival::TABLE_REACH` (race 47540819804: both crafts went to a table 33 blocks off and failed "Unopened"). 5. A ride is no water trap: seated, the feet are over water and the soak count would cut a crossing at 600 ticks.

**Judged (the bar as the director read it, Dec 5 8:40 AM):** a spawn-to-Nether median is censored (0 of 168 bots reach the Nether by 72,000 in 81c's races), so the overworld leg is each overworld stage's median run tick (unreached = the cap, 36,000), pooled over shore, cold, jungle, near-wreck and beached-wreck, two races an arm, 14 bots a seed a race (140 bots an arm). Main 48c2721d (47543294742, 47550743443, 47556835759, 47565309556) against 32b87d4d (47565306834, 47573273884, 47573276469, 47579386931):

| stage | main k/140, median | 73d k/140, median |
|---|---|---|
| log | 116, 1,720 | 132, 1,440 |
| table | 110, 4,450 | 128, 3,610 |
| stone_pickaxe | 103, 9,990 | 120, 8,680 |
| gear | 28, censored | 30, censored |

Bots that trod water to the run's end (5 or more stalled escapes): 26 against 1 (near-wreck 19 against 0). Far banks chosen: 104. Boats: 6 made by 5 bots (spare wood before a pickaxe, or a pickaxe held), 1 leg across (cold, 28 swum cells, 24.3 blocks afloat at 0.300 a tick, picked up). Most of the gain is the far bank; on these seeds long swims after the first wood are rare (16 "boat leg unmet" notes in 140 bots, most with no wood). Per seed, near-wreck carries the change (log 22 against 11 of 28); gear was lower in two single pairs (5 against 10 in the escape pair, where cold went 1 against 6 with the new paths firing 0 times) and not over the four races (30 against 28).

**Not verified:** a boat crossing an ocean on the overland (no ocean seed reaches it); a boat used to escape open water (the far bank swims).
