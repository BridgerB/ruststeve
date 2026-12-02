---
title: Critical hits
description: When a strike is a critical one (issue 74, plan::strike) - the jar's crit test, the server's fall read from our moves, the helper that jumps so the charged swing lands on the fall, its refusals (a low ceiling, a blow box, an edge, the danger line, the dragon), the model's crit and the c01 parity rows.
type: reference
tags: [plan, combat, strike, crit, sim, parity]
aliases: [crit, crits, critical hit, critical blow, strike::when, plan::strike, CritRules, crit.toml, canCriticalAttack, falling blow, c01]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@e51a7cf clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/strike.rs#pub fn when("
  - "ruststeve:crates/plan/src/strike.rs#pub fn falling(w: &World, b: &Body, rules: &CritRules) -> bool {"
  - "ruststeve:config/crit.toml#multiplier = 1.5"
  - "ruststeve:crates/sim/src/life.rs#pub(crate) fn crit(&self) -> bool {"
  - "ruststeve:crates/plan/tests/strike.rs#fn the_helper_picks_the_falling_tick() {"
  - "ruststeve:crates/plan/tests/strike.rs#fn it_refuses_under_a_2_high_ceiling() {"
  - "ruststeve:crates/plan/tests/strike.rs#fn it_never_fires_on_a_dragon_part_or_id() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[combat-and-pacing]]"
  - "[[server-model]]"
  - "[[parity-table]]"
---

# Critical hits

Issue 74 (`docs/problems/crits.md`). A blow struck while the body falls deals half as much again: an iron sword's 6 becomes 9.

## Key files
- `config/crit.toml`: the jar's numbers with their sources (javap probes 46205419906 and 46206137280).
- `crates/plan/src/strike.rs`: `when`, `Target`, `Weapon`, `Guard`, `CritRules`.
- `crates/plan/tests/strike.rs`: the falling tick picked, the refusals, the dragon never.
- `crates/sim/src/life.rs`: the model's crit (`Sim::crit`, inside `on_attack`).
- `crates/bot/src/script.rs`: `crit:<plain|jump|sprint>` for the c01 rows.

## How it works
- **The jar**: `Player.attack` multiplies the charge-scaled damage by 1.5 when the charge is over 0.9 and `canCriticalAttack` holds (fallen more than 0, off the ground, not climbing, not in water, not blind, not riding, a living target, not sprinting), and sends `animate` 4 for the target. A crit is never a sweep.
- **What the server sees**: its fall comes from our moves (a move down adds to it; a landing or a move up resets it), and the bot sends a tick's acts before that tick's move, so a strike is judged on the body as it stands when chosen. `falling` reads that body: off the ground, fallen, its last move down (`vel < -GRAVITY x DRAG`), not in water or climbing.
- **The helper**: predicts the jump's arc with the physics' own `step`; on the ground it jumps when the arc's first tick falling in reach is no earlier than the swing's charge (7 ticks in the open), so the crit costs no time; in the air it waits at most `wait_ticks` for such a tick; else a plain blow with its reason.
- **Refusals** (a plain blow, never a jump): the dragon (its parts are no `LivingEntity`; a crit on its id lands on the body, 3.25 against the head's plain 6), a target not living, a creeper (`never_jump_at`: never fought) or any creeper within `never_jump_within` 8 of the feet, at or under the danger line, two hostile mobs or more in reach (`crowd`), a melee foe whose next blow (`foe_attack_every` 20 after its last swing seen, `FoeNext`) could land before the body does, or none of whose swings has been seen, blind, in water, climbing, sprinting, a rise under `min_rise` (a 2-high ceiling), a blow box the body would rise into, a fall beside the feet.
- **The ledger**: `strike crit` or `strike plain: <reason>` (`Strike::note`), written by each caller.
- **Callers**: `plan::defend`'s Fight stance, every blow (a shooter's only with `shooter_crit`); not yet the hunt.

## The model and the parity rows
- The model's `on_attack` multiplies by `CRIT_MULTIPLIER` under the same test, from its own fall, ground, water, climbable and sprint state (blindness and riding are not modelled), and sends `animate` 4 for a blow that hurt. `strike_dragon` has none.
- Rows `c01-crit`, `c01-plain`, `c01-sprint`: a zombie with no AI 1 east in a stone box on Normal, three full-charge iron blows 24 ticks apart. Plain 5.9 three times leaves it alive, crit 8.86 three times kills it: the class's `kills` compares real and model.

## Limits
- The arc is predicted with nothing else pressed; a caller that walks while it jumps lands elsewhere, and the strike goes only on a tick falling in reach now.
- The model applies no armour to mobs.
