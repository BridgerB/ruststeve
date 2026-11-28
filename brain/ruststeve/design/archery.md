---
title: Archery against mobs, from the jar
description: What the 26.1.2 jar says about shooting mobs (issue 76) - which mobs an arrow can hurt (never an enderman), their health, an arrow's damage and crit, fireballs and arrows, arrow pickup and despawn, skeleton loot, and which packets carry a mob's motion.
type: reference
tags: [plan, bow, arrow, mobs, blaze, ghast, enderman, skeleton, jar]
aliases: [archery.toml, arrow damage, arrow pickup, enderman arrows, ghast fireball, set_entity_motion, skeleton loot]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@1dfcf4f
sourceRefs:
  - "ruststeve:config/archery.toml#arrows_hurt = false"
  - "ruststeve:config/archery.toml#base_damage = 2.0"
  - "ruststeve:config/archery.toml#arrow_returns_ghast_fireball = false"
  - "ruststeve:config/archery.toml#strike_returns_ghast_fireball = true"
  - "ruststeve:config/archery.toml#despawn_ticks = 1200"
  - "ruststeve:config/archery.toml#equipment_drop_chance = 0.085"
  - "ruststeve:config/archery.toml#motion_threshold_sq = 1e-7"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[end-bow]]"
  - "[[sprint]]"
---

# Archery against mobs, from the jar

Every number issue 76's planner and sim use for shooting mobs, read with javap from the 26.1.2 server jar: probe 46171938966 (the mob, arrow, bow, fireball and tracking classes, loot tables, tags) and probe 46173097642 (`Player`, `Entity`, `DropChances`, `DefaultAttributes`, `Items`). The numbers, each with its class and method, are in `config/archery.toml`. The arrow's flight and the box margin are in [[end-bow]]. Mob boxes and update intervals come from datagen.

## Key files
- `config/archery.toml`: the numbers.
- `docs/problems/bow-mobs.md`: what the issue does with them (walls 1 and 2 rest on the facts here).

## What the jar says
- **Endermen are never shot.** `EnderMan.hurtServer` sends any `#is_projectile` source (arrow, trident, mob projectiles, fireballs, thrown, wind charge) to up to 64 `teleport()` tries and returns before `Monster.hurtServer`. It takes no damage and sets no anger, target or last-hurt-by on the shooter. The arrow flies on past a teleported enderman, and bounces back (x0.2) if every try failed.
- **Health**: skeleton, stray, wither skeleton, blaze 20; bogged 16; ghast 10; enderman 40.
- **Damage**: `ceil(|v| x 2.0)` at the hit. A full draw (20 ticks, speed 3.0) does 6 at launch and 5 once it slows under 2.5. A crit (full power only) adds `nextInt(damage / 2 + 2)`: 6 to 10. A 20-health mob takes 3 or 4 arrows, a ghast 2. Each shot costs the bow 1 of its 384.
- **The sim's arrow** (`crates/sim/src/arrow.rs`) does the jar's `ceil(|v| x 2)` less the mob's natural armour (`CombatRules.getDamageAfterAbsorb`; armour 2 on the zombie family, so 6 on a husk is 5.904) and no crit; the real server adds `nextInt(d / 2 + 2)` on a full draw (real husk hits 9.84 and 7.872 were crits of 10 and 8), so the sim's arrows per kill is an upper bound and never evidence: arrows per kill come from real runs only.
- **Fireballs**: an arrow never returns a ghast fireball (`AbstractHurtingProjectile.hurtServer` is false, so the arrow bounces). A strike does: `Player.attack` calls `deflectProjectile`, which aims it along the look (`AIM_DEFLECT`) for anything in `#redirectable_projectile`. A blaze's `small_fireball` is not in that tag, so it is never returned.
- **Pickup**: the bot's own arrows are `ALLOWED` (set by `setOwner` for a player owner), a skeleton's stay `DISALLOWED`. One can be taken 7 ticks after it sticks (`shakeTime`), with room in the inventory, and is gone after 1200 ticks in the ground.
- **Loot**: skeleton, stray and bogged drop 0 to 2 arrows; the wither skeleton none; a blaze 0 to 1 rod, only when killed by a player. A skeleton's bow drops at 8.5% when recently hit by a player, damaged.
- **Motion on the wire**: on each update tick a tracked mob gets move packets (forced every 60 ticks) and, since every mob here has `trackDeltas`, `set_entity_motion` when its `deltaMovement` changed by over 1e-7 squared. That value is after friction (about 0.546 of the tick's move on the ground), so the seen velocity is taken from consecutive moves.
- **Flight**: blaze as in `crates/sim/src/life.rs`. A ghast gets a push of 0.1 toward a random point within 16 every 2 to 6 ticks, with air drag 0.91.

## Gotchas
- An arrow shot at an enderman is not merely wasted: the enderman jumps, possibly into view.
- A shot that did no damage (a fireball, a teleport that failed) comes back at 0.2 of its speed and drops as an item where it stops. It is still the bot's to pick up.
- Health is the attribute default. Difficulty and armour are not counted here (skeletons spawn unarmoured unless equipped).

## See also
- [[end-bow]] - the arrow's flight, the margin, the crystal shot.
- [[sprint]] - the same probe method for the sprint numbers.
