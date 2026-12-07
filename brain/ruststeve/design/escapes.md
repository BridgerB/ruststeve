---
title: Escapes
description: How the bot gets out of water, lava and fire (plan::escape, issue 12b, a port of the core of clojurecraft's trap.clj and swim.clj) - always-rows checked every tick ahead of every goal, the trap re-derived with hysteresis, one bank chosen and held, digging a lid or a wall when stuck, a notch when there is no bank, fleeing lava at once, and the parity rows that run the planner.
type: reference
tags: [plan, escape, survival, water, lava, fire, always-rows]
aliases: [always-rows, escape-water, escape-lava, escape-fire, Escape, Traps, TrapKind, swim-out, flee, bank, notch, lid, Aim::Hold, plan:hold, dry land]
status: verified
lastUpdated: 2026-12-07
verifiedAgainst: ruststeve@3571688a clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/escape.rs#pub fn tick(&mut self, w: &World, body: &physics::Body, door: bool) -> Option<TrapKind> {"
  - "ruststeve:crates/plan/src/escape.rs#pub fn step(&mut self, w: &World, tick: u64) -> (Controls, Option<Act>) {"
  - "ruststeve:crates/plan/src/lib.rs#fn always(&mut self, w: &World, body: &physics::Body, tick: u64) -> Option<Controls> {"
  - "ruststeve:config/goals.toml#id = \"escape-water\""
  - "ruststeve:crates/bot/tests/escape.rs#fn a_pit_with_no_bank_is_notched() {"
  - "ruststeve:crates/plan/tests/water_escape.rs#fn seagrass_under_water_is_no_bank() {"
  - "clojurecraft:src/clojurecraft/trap.clj#(defn trapped-tick"
  - "clojurecraft:src/clojurecraft/swim.clj#(def bank-radius 16)"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[planner]]"
  - "[[goal-table-and-needs]]"
  - "[[mc-water]]"
  - "[[digging]]"
  - "[[parity-table]]"
---

# Escapes

Issue 12b. clojurecraft's first three always-rows, as data and a small state machine: nothing is stored about the task they cut, since the needs planner re-derives it from what is held once the trap clears.

## Key files
- `config/goals.toml`: the `[[always]]` rows (`escape-water`, `escape-lava`, `escape-wall`, `escape-fire`, priority 0), read into `plan::make::Table::always`.
- **Lava at the door** (blaze wall 22): `Traps::tick(w, body, door)` also answers lava over the head or beside the head or feet (`escape::lava_door`) as the lava trap, unless the task is a cast or a scoop, or the body is over the lit end portal (`end_portal::over_portal`, issue 20d wall 11: the room's lava under the portal's cells). The escape seals that cell with a held block (`MAX_LAVA_SEALS` 16, clicked on a full block beside or under it) before it flees. Nether lava ran down three bots' own stairs and killed each in 80 ticks.
- `crates/plan/src/escape.rs`: `Traps`, `Escape`.
- `crates/plan/src/lib.rs`: `Plan::always`, called every tick before the task and before the "finished" check, so it runs after the aim is met too.
- `crates/bot/tests/escape.rs`: a pond, a shaft under a dirt lid, a pit with no bank (with a wooden pickaxe and by hand), lava and fire, each closed-loop against the model.

## How it works
- **The trap** (`Traps::tick`, `trapped-tick`): lava on any contact; water once the eyes have been under for 20 ticks or the body afloat for 60 (since issue 71 the count holds, never clearing, while it swims on with the eyes out at `SWIM_PACE`, 0.05 a tick or more on the plane: a route may swim; noted "escape: afloat but swimming on, no trap" as each such swim starts; and 600 ticks in water without dry land, `SOAK_AFTER_TICKS`, is a trap however it swims, noted "escape: soaked, in water too long"); a fire block the body's box touches. Water and lava hold until dry land (on the ground, no water in the box or at the eyes, a full block under the feet) has been held 6 ticks. Only the kinds the table's always-rows name are answered.
- **Preemption**: a trap of a kind not already escaping cuts the task in hand (a plan event `escape-<kind>` with what was cut), starts an `Escape`; the trap clearing ends it (`out of the <kind>`) and the planner chooses again at once.
- **Water**: one bank, chosen once and held: the nearest standable cell (a full floor, two clear cells, no lava beside) within 16 on the plane, from 3 below the water's surface cell to 1 above. Forward and jump into it; the physics' out-of-liquid impulse is the only lift. No progress (0.05 blocks) for 40 ticks → dig what is in the way (a lid over the head with the eyes under, then the wall at head height toward the bank, never the bank's floor), else refuse the bank and choose again. No bank → a notch: a cell at the surface beside the water with a full floor and something to dig in it and over it; since issue 71, pressing into it with the eyes out, jump is let go (the bank's lift, the only one under the jar's rules, asks the box free 0.6 up, which under a notch two high holds only once the feet sink 0.4 under its floor), the quickest to break with what is held (dirt before stone by hand), then the nearest; its cells are dug only with the eyes out of the water (under it the break time is five times longer). **The water it came for** (blaze wall 10): afloat with an empty bucket and no water bucket, the escape first fills the bucket from the nearest remembered source the eye has a clear use on (`Scoop::from_here`), once, then swims out. **A pour from above** (blaze wall 11): with the eyes under and water in the cell over the head, a held block (cobblestone first) is put into that cell, clicking the stone round it (`escape::against`), up to 6 tries; a lid or wall with water over or behind it is never dug (`holds_back_water`). A diagonal bank is steered at through the open cardinal cell first (`escape::waypoint`, blaze wall 14: straight at it a stone corner held a bot 25,000 ticks); the escape keeps a trail of its last 12 choices, printed when it stalls. **A bank refused** (no nearer, nothing on the way it may dig) is past a swim's reach: the next search takes a notch beside the body before another bank, and a notch is never cut in a cell with water over it or beside it on the level (race 45343519424 lane 2: nine banks behind stone holding an aquifer back, refused in turn for 21,000 ticks; `water_far_from_any_bank_is_notched_beside_the_body`). **Far out** (issue 73): no bank within 16 and no notch, the nearest standable dry cell within `FAR_BANK_RADIUS` 64 ("far bank … from …"), swum to; none, the body swims on along its yaw instead of treading water. Before it, a bot an explore leg took 32 blocks out trod water at one cell to the run's end (races 47493236587 and 47493239148, near-wreck: 12 of 28 bots, about 20,000 ticks each); the report counts "far banks" and "swum on" (`far_out_in_open_water_the_escape_swims_to_the_far_bank`). **A ride** (issue 73): seated in a boat the feet are over water and off the ground; riding is never afloat or soaking, so a crossing is no trap (`seated_in_a_boat_over_water_is_no_trap`). **The lift's two needs** (issues 170 and 172, `docs/problems/water-escape.md`): the lift asks the box 0.6 up free of the water's cells (whole cells, vanilla's `containsAnyLiquid`) and of solids. So pressing into the bank off the ground with the feet under the water's top less 0.6 (`escape::under_lift`), jump stays held (noted once "escape: swim up to the lift's height", counted as "rise ticks" in the report): issue 71's let-go is for feet over that height. And stuck with nothing else in the way, the lowest full cell over the feet's own column up to the target's head height is dug (`escape::lift_lid`, never one holding water back; noted "escape: lid over the lift dug at …", counted as "lift lids"). Race 47626280828 lost 10 bots to `no-progress` in escape on these two, banks a cell up refused in turn for 24,000 ticks (`water_a_cell_deep_under_a_roof_is_climbed_out_of`, `flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank`). **The air rule** (`end::Plan::drown_guard`, every dimension): outside the End, with the eyes in water under a shut cell it goes at once, not at `LOW_AIR`, and first swims a cell sideways to air over a side the body fits ("air: swim to the air beside at …") before digging up (`shut_over_the_eye_the_air_beside_is_swum_to`; the same race drowned 11 bots in stairs cut into water, the dig begun at 99 air). A dig up with a floor within two cells under the feet lets go of the jump so the body lands: under water a dig breaks at 5 times the dry time on the ground and 25 afloat, a stone ~300 ticks, the whole air ("air: dig from the floor, not afloat", `end::floor_under`, `roofed_in_a_flooded_shaft_the_dig_over_the_head_is_done_from_the_floor`; race 47653656184 lane 0 bot 2, issue 170). With no air straight up (shut over the eye, or a sealed pool whose water ends at rock), the nearest cell with air over it, joined to the feet through water and air only (so every cell shows a face: no X-ray), within 15 cells and the air left at 20 ticks a cell, is swum to before any dig ("air: swim back to the air at …", `end::nearest_air`, `end::air_straight_up`, `in_a_sealed_pool_the_tunnel_dug_into_it_is_swum_back_to`; the same bot's strip had broken into an aquifer roofed at y 20, its own tunnel's air a cell down and a cell south). The swim back is for the air short (its reach counts 100 ticks of drown hits past the air's end), a drown hit, a sealed pool over the eye, or a route begun; fired early under a shut cell at high air the guard digs it as before, since swimming back at full air undid the escape's notch (`water_far_from_any_bank_is_notched_beside_the_body`). Its route or dig in hand, the guard holds until the eye is out. Afloat with no floor in reach the swim back goes first at any air (the dig there is the 25-fold one), and a dig in hand is let go once its cell is open (the guard came for air, not the drop) or for a way back once the air is short ("air: dig over the head let go at …"; race 47690306120 bots 1, 3 and 7). **A deep sealed pool** (issue 176, race 47701700122 lane 0 bot 7): a route once begun keeps the search's whole reach (the air's budget fell faster than the body sank, and the guard let go 13 cells from its cave; noted once a route "air: swim back held past its budget to …"), and a route's step straight down holds the sneak (`goDownInWater`, 0.04 a tick). The water escape never rises with the eyes under water shut overhead while air is in reach through the water: it swims the route to that air instead (noted "escape: water shut overhead, no rise", counted as "shut-overhead ticks"; `under_the_roof_of_a_deep_sealed_pool_the_swim_back_is_held_to_the_cave`, `on_the_floor_of_a_deep_sealed_pool_the_escape_swims_to_the_cave_not_up`). A shaft with no air in reach still rises to its lid. The air rule never digs a shut cell with water over it, as the escape's digs never do (race 47701700122 bot 2 dug out its own escape's seal under an aquifer; "air: no dig up, water over …", `a_shut_cell_holding_a_pool_back_is_not_dug_up_into`). Under such a roof the guard does not fire early at full air: there its one-cell swim to air and the escape's way back under the roof took turns for 24,000 ticks (race 47718759350 bot 0); short air or a hit still fire it.
- **Water plants are water** (fx-gear, `docs/problems/ready-escape.md` wall 1): seagrass, tall seagrass and kelp have no collision and the routes class them clear, so the bank search took a lake floor's seagrass for dry banks and the water's top read a seagrass column as air; race 47778094173's rs-l07-b05, shut in a pocket under a lake, swam at such banks 2 to 3 over its water for 22,500 ticks. `escape::is_water` counts them, and `Escape::footing` takes no cell with water or a water plant at the feet or the head; a search whose old pick was such a cell is counted in the report ("seagrass banks passed over"), the first noted "escape: seagrass is no bank" (`seagrass_under_water_is_no_bank`).
- **Lava**: the nearest standable cell within 6 (dy −1 to +2), at once; jump is held in lava.
- **Fire**: the nearest standable cell within 2 (a fire cell is never standable).
- An escape dig collects nothing, and a block water flows into counts as gone ([[digging]]).
- **`Aim::Hold`** (`--goal hold`, `plan:hold` in a moment): no goal, only the always-rows.

## Evidence
- Model tests: all six pass; the lidded shaft takes 619 ticks and costs 8 health; the pit by hand fits in 4000 ticks.
- **Parity** (issue 12b rows, the planner run by `plan:hold`): a stone-walled pond, a lava cup and a fire block on landings 0, 1 and 2: **9 of 9** real against the model locally, down to the final cell.
- The lava rows carry fire resistance: in real the lava is laid under a bot already standing there, which sits in it through the start and the settle before the planner runs and dies in about 80 ticks; the rows check the flee, and 12a's lava rows the damage.

## Limits
- On fire with water near, the bot does not yet walk into it: burning runs out (8 s from a fire block, 15 s from lava).
- An escaped trap leaves no fact for later routes; walks and stairs already refuse water and lava.
- An escape has no timeout; its progress invariant changes the bank or digs, it never gives up while trapped.

## Issue 13b
- **A wall** (`TrapKind::Wall`): the eyes in a full block (gravel fallen into a tunnel, `in_wall` damage): the eye and feet cells are dug with the best tool held.
- **A swim off an island** (`Escape::swim`, `Task::Swim`): the water escape's machinery with its bank preset to dry footing 10 to 32 blocks away, started by the planner when it gives up beside water ([[planner]]); the water row does not cut it (it is in water on purpose), lava, fire and a wall do. Model test: an island 3 wide in a lake 41 wide.

## Issue 16: what an escape says (docs/problems/nether-walk.md)
- An escape's end is written with what it did (`Escape::report`: seals, digs, refusals, the trail): on "out of the lava" and when the run ends with the escape running ("escape-lava ended with the run"). Its start says whether the lava was at the door, and where.
- `lava_door` also sees lava one cell over the head's height beside its column (the ring at y + 2), last in its order.
- Soul sand is dry land for a trap to clear on.
- **No X-ray at the door** (`lava_door_at`): only lava with an open face counts (`escape::exposed`); lava shut in round a one-wide tunnel is never seen (test `lava_shut_in_over_a_tunnel_is_not_at_the_door`).
- **A notch before another bank**: once a bank is refused, a notch beside the body is tried before the next bank ("notch before another bank at …"), and a notch never opens a cell with water over or beside it (race 45343519424 lane 2 floated 21,000 ticks in an aquifer; test `water_far_from_any_bank_is_notched_beside_the_body`).
- **A still lava door** (issue 82's races, docs/problems/nether-walk.md): a lava escape that ends with no seal and no health lost counts a flee of its door (`Traps::fled_unsealed`, "lava door … fled unsealed"); at `DOOR_STILL_AFTER` (3) that door is still lava ("… held still") and `Traps::door_at` no longer answers it. Race 47537426132 had the escape and the explorer take turns at a soul sand valley's pool edge for 11,000 ticks, soul sand leaving the seal no face (tests `a_door_fled_unsealed_three_times_is_still_lava`, `a_flee_counts_unsealed_and_unhurt_only`).


## Issue 56: the escape's pace
- The escape's move asks to sprint; the pace gate ([[sprint]]) refuses it in water and lava and toward either, so a swim or a lava escape walks and a fire escape on land runs.

## Issue 84: work in water on purpose
A sunk wreck's deck dig, and the fetch from the chest under it, stand in water on purpose: while `StructuresState::in_deck_work` holds, a water trap waits for them (other traps do not), and for any fetch that plunges or dives to its chest (structures wall 12a: its own air check brings it up), noted once a deck "structure chest: ... stays in the water". Smoke 47151088280: escape-water cut every deck dig within 40 ticks and the hole never opened. Swims and boats were already exempt the same way.

## See also
- [[mc-water]] - the water physics the escape relies on.
- [[server-model]] - the damage the trap costs.
- [[food-and-hunting]] - the eat and hunt rows after these.
