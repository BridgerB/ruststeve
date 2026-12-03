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
