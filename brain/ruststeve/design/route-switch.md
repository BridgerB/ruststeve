---
title: The route switch (lean gate)
description: The data switch in config/route.toml that picks the gear gate before the Nether - lean (an iron pickaxe, the default) or current (iron armour and a sword) - what each asks for, the paired evidence that made lean the default, and the note it writes.
type: reference
tags: [plan, route, gear, lean, switch, nether, iron]
aliases: [route switch, lean route, ROUTE_LEAN, gear-lean, route.toml]
status: verified
lastUpdated: 2026-12-12
verifiedAgainst: ruststeve@0645b196
sourceRefs:
  - "ruststeve:crates/world/src/stage.rs#pub const ROUTE_LEAN: bool"
  - "ruststeve:config/route.toml#[switch]"
  - "ruststeve:crates/plan/tests/route.rs#fn the_lean_route_is_the_default() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[goal-table-and-needs]]"
  - "[[portal-cast]]"
---

# The route switch (lean gate)

`config/route.toml` `[switch] lean` is read at compile time (`world::stage::ROUTE_LEAN`), so one commit can race both routes. It decides what the `gear` gate (`plan::geared`, `Stage::Gear`) asks for before the Nether supplies.

- **lean = true (the default since Dec 11)**: the gate is an iron pickaxe held; the planner uses the `gear-lean` row (8 raw iron, 6 coal). With the bucket and flint and steel the portal row makes, that is about 7 iron, as speedrun routes spend. One shield is made right after the pickaxe from the iron and wood held, where the bot stands (#168, docs/problems/shield.md wall 5; it waits while that would be a trip); armour is not made.
- **lean = false (the current route)**: the `gear` row asks for an iron helmet, chestplate, leggings and a sword, 22 iron.

## Evidence
Two paired scoreboard races, 16 seeds x 14 bots, same commit apart from the switch: nether 10 (current) -> 24 (lean) of 224 bots, ready 24 -> 194, deaths before the Nether 50 -> 58, deaths after 0 -> 7. A lean arm that crafts armour once 26 ingots are held fired in 2 bots only and gained nothing.

## What it writes
The ledger note "lean route: gear-lean row" once, when the lean row is first chosen.

## Where the lean bots are lost next
They pile up at `nether|cap|stairs` (the stairs step before the portal), not at the gear step.
