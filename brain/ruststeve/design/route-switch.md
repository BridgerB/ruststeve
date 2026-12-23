---
title: The route switch (lean gate)
description: The data switch in config/route.toml that picks the gear gate before the Nether - lean (an iron pickaxe, the default) or current (iron armour and a sword) - what each asks for, the paired evidence that made lean the default, the cast_first switch (no second stocking but the logs), and the notes they write.
type: reference
tags: [plan, route, gear, lean, switch, nether, iron]
aliases: [route switch, lean route, ROUTE_LEAN, gear-lean, route.toml]
status: verified
lastUpdated: 2026-12-22
verifiedAgainst: ruststeve@30fede3b
sourceRefs:
  - "ruststeve:crates/world/src/stage.rs#pub const ROUTE_LEAN: bool"
  - "ruststeve:config/route.toml#[switch]"
  - "ruststeve:crates/world/src/stage.rs#pub const ROUTE_CAST_FIRST: bool"
  - "ruststeve:crates/plan/tests/cast_first.rs#fn with_no_logs_the_wood_comes_first() {"
  - "ruststeve:crates/plan/tests/remake.rs#fn a_table_at_hand_is_taken_up_not_crafted_again() {"
  - "ruststeve:crates/plan/src/lib.rs#const DESCENT_SPARES: i32 = 1;"
  - "ruststeve:crates/plan/tests/route.rs#fn the_lean_route_is_the_default() {"
  - "ruststeve:crates/world/src/stage.rs#pub fn gear_passed(w: &World) -> bool {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[goal-table-and-needs]]"
  - "[[portal-cast]]"
---

# The route switch (lean gate)

`config/route.toml` `[switch] lean` is read at compile time (`world::stage::ROUTE_LEAN`), so one commit can race both routes. It decides what the `gear` gate (`plan::geared`, `Stage::Gear`) asks for before the Nether supplies.

- **lean = true (the default since Dec 11)**: the gate is an iron pickaxe, held now or made before (`world::stage::gear_passed`: once `Stage::Gear` was reached the gate stays passed, so a worn-out iron pickaxe is not mined for again); the planner uses the `gear-lean` row (8 raw iron, 6 coal). With the bucket and flint and steel the portal row makes, that is about 7 iron, as speedrun routes spend. A shield comes later from iron in hand; armour is not made.
- **lean = false (the current route)**: the `gear` row asks for an iron helmet, chestplate, leggings and a sword, 22 iron.

## Evidence
Two paired scoreboard races, 16 seeds x 14 bots, same commit apart from the switch: nether 10 (current) -> 24 (lean) of 224 bots, ready 24 -> 194, deaths before the Nether 50 -> 58, deaths after 0 -> 7. A lean arm that crafts armour once 26 ingots are held fired in 2 bots only and gained nothing.

## What it writes
The ledger note "lean route: gear-lean row" once, when the lean row is first chosen, and "lean route: gate kept, the iron pickaxe gone" once, when a row is first chosen with the gate passed and no iron pickaxe held.

## The gate stays passed
The iron pickaxe is the digging tool (250 uses) and wears out long before the cast. In the two lean races of the evidence, 162 of 194 kit holders held no iron pickaxe again before the Nether and went back to the `gear-lean` row 487 times; 35% of their bot-ticks after the kit were spent without one (docs/problems/lean-gate.md). `plan::geared`, `plan::kit_made` and `Stage::Ready` read the kept gate; `Stage::Gear.holds` is still "held now".

## Cast first (cast_first = true, lean only)
`[switch] cast_first` (`world::stage::ROUTE_CAST_FIRST`, the default of `Plan::cast_first`) drops the second stocking on the lean route: once the kit is whole, `clean_flow` stocks only the stock row's wood until `READY_LOGS` (4) logs are held (note "cast first: logs before the descent", once), then goes straight to the descent and the cast (note "cast first: no second stocking"): no meat hunt and no bow. With the logs short and dusk near, the wood gather shelters in a night hut until dawn first (7 of 8 bots of the judged after arm did). Judged on one pair from the lean `iron_kit` snapshot of race 48720736143 lane 0, 8x1, cap 72,000: Nether 1/8 (main 9d36cb05, race 49074648531) -> 5/8, median 40,880 (291b7108, race 49079393471); both notes 8/8. A first version that also skipped the logs went 0/8 against 5/8 and was dropped: the lean bot gets its logs at the second stocking, and without them it climbed out for wood mid-descent (docs/problems/lean-gate.md walls 2 and 3). Tests that read the second stocking set `cast_first = false`.

The kept log reserve (docs/problems/lean-gate.md wall 8; `[survival] spare_log_reserve = 4` in config/goals.toml, 0 is off): the goal rows' 24-stick spare crafted every log of the first stocking away before the kit was whole (race 51138046838: 60 of 64 kit holders noted "cast first: logs before the descent" with a median 0 logs and 21 sticks held), so until the race is readied no spare runs a craft from logs while the logs held are at or under the reserve (`make::spare_keeps_logs`; a need still takes them), and the first stocking gathers the reserve on top of `stock_logs`. Note, once a bot: "log reserve: logs kept from the spares". Judged on one from-spawn pair (six worlds, 84 bots an arm, races 51187710987 and 51204588125): Nether 48 against 39, kit to Nether median 22,720 ticks against 33,600, the log check's note in 12 bots against 63.

On cast first's descent (the race aim, `readied`, the switch on, lean) nothing is remade from the carried wood (docs/problems/lean-gate.md wall 5; judged on one AFTER arm, race 49146005840: Nether 7 of 8, median 44,360, against 2 of 8, median 45,380, on race 49118135773): the needs planner's next step a new crafting table while one placed stands within `TABLE_AT_HAND` and none is held, that one is dug or walked back to (`Plan::table_remake_refused`, note "remake refused: crafting table, one at hand"); and the spare row keeps `DESCENT_SPARES` (1) stone pickaxe with spare uses, not `spare_pickaxes` (2) up to the nether kit's 4 (note "remake refused: stone pickaxe, one with spare uses held"). The nether-kit row makes its four and its table at the lit portal. Race 49118135773 (the BEFORE): 10 tables and 24 stone pickaxes crafted in 6 bots between "no second stocking" and a lit portal; the 3 that lit held 0 or 1 log there.

## Where the lean bots are lost next
They pile up at `nether|cap|stairs` (the stairs step before the portal), not at the gear step.
