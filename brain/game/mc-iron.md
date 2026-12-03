---
title: Where iron is
description: Where a 26.1.2 world puts iron (the three ore bands, chests, golems), what a player sees of it from the surface, and the order strong players take it in.
type: reference
tags: [game, iron, ore, mining, worldgen]
aliases: [iron ore, iron band, upper iron, mountain iron, ore distribution, y 16, y 232, iron golem, shipwreck chest]
status: verified
lastUpdated: 2026-12-03
verifiedAgainst: ruststeve@46b17553
sourceRefs:
  - "ruststeve:config/goals.toml#26.x iron is mostly in a band from y -24 to 56 that peaks at 16 (docs/problems/iron-kit.md)."
  - "ruststeve:config/goals.toml#Iron's middle band in 26.x (docs/problems/iron-kit.md wall 1); under -54 caves are lava."
related:
  - "[[game/_moc|Game]]"
  - "[[iron-search]]"
  - "[[mc-dig-timing]]"
---

# Where iron is

Iron is the gate from stone tools to everything after them: a pickaxe (3), a bucket (3), flint and steel (1), then armour. A 26.1.2 world puts it in three ore bands, every one of them in every overworld biome, and in a few chests and one mob. The numbers below were read from the 26.1.2 server jar's own data (`data/minecraft/worldgen/placed_feature/ore_iron_*.json`, `configured_feature/ore_iron*.json`, `worldgen/biome/*.json`, `loot_table/...`), which no `brain/sources` line covers: re-read them from the jar when the version moves.

## The three bands (per 16x16 chunk)
| feature | veins a chunk | vein size | heights | shape |
|---|---|---|---|---|
| `ore_iron_upper` | 90 | 9 | y 80 to 384 | triangle, peak y 232 |
| `ore_iron_middle` | 10 | 9 | y -24 to 56 | triangle, peak y 16 |
| `ore_iron_small` | 10 | 4 | bottom to y 72 | uniform |

- **Per layer of rock**, a triangle's peak density is 2 x count / span: the middle band's peak at y 16 is about 0.25 veins a layer a chunk; the upper band's peak at y 232 is about 0.59, and it passes the middle band's peak at about y 130 (0.59 x (130 - 80) / 152 = 0.19 at 130, 0.27 at 150). Rock above y 130 holds as much iron as y 16, rock above y 150 more.
- **Every overworld biome** lists all three features (54 biome files, plains and oceans included). The upper band is only rock where the ground stands over y 80: hills, plateaus, mountains, a badlands mesa, a pale garden's highland. A spawn at y 100 or more sits on it.
- **Air does not hide iron**: `discard_chance_on_air_exposure` is 0 for both iron features, so cave walls, ravine walls and cliff faces show iron at the full rate of the rock behind them. (Diamond and others discard some exposed blocks; iron does not.)
- **Stone or deepslate**: the ore is `iron_ore` in stone-like rock and `deepslate_iron_ore` in deepslate; deepslate (under y 0, mixed to y 8) digs at twice stone's time ([[mc-dig-timing]]).

## What a player sees from the surface
- Mountain and hill faces above y 80, where the upper band breaks the surface: iron shows on the bare stone, often many blocks of it, from far off.
- Cave mouths and ravines: their walls at any height are exposed rock at the band's rate; a ravine shows a whole wall from its rim.
- Under y 0 everything is deepslate, slower, and the middle band thins to nothing at y -24; under y -54 caves fill with lava.

## Other iron
- **Iron golem**: drops 3 to 5 ingots (`entities/iron_golem`); villages spawn them. A golem fights back (it is neutral until struck), so it is a late or never option for a stone-tooled bot.
- **Chests** (rolls, then weight among the pool's entries): shipwreck treasure, iron ingots weight 90 of the pool at 1 to 5 each over 3 to 6 rolls; buried treasure, ingots 1 to 4; village weaponsmith (ingots 1 to 5, iron armour and tools), toolsmith (ingots, an iron pickaxe), armorer; ruined portal, 9 to 18 nuggets an entry. A village or a shipwreck in view is a few minutes' iron; neither is on every spawn.

## How strong players take it
- **The pickaxe and the bucket first**: 3 + 3 iron, then flint and steel (1). Armour comes after, if at all, in a speedrun.
- **Read the surface first**: a cliff or mountain face with exposed iron, or a ravine or cave mouth, is walked to before any blind digging. Iron on a face is mined from where it shows.
- **Going down where caves open**: a cave mouth is a free tunnel with walls already exposed; players follow caves down rather than digging stairs.
- **Blind mining last**, at the band's peak (y 16 in stone, or high in a mountain), branch tunnels with fresh rock on both sides.

## Gotchas
- **A bot that only sees the middle band digs 100 blocks down from a mountain** to reach y 16 when the rock it stands in above y 130 is as rich, and shows its iron on its faces.
- A vein is a blob of up to 9; one seen ore usually has neighbours behind it, which become exposed once it is dug.

## See also
- [[iron-search]] - the bot's search for iron by sight.
- [[game/_moc|Game]]
