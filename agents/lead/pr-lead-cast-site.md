The cast site becomes a pure decision with its weights in config, and the site choice's pool rule counts lava it cannot see. Nether entry from spawn goes from 50/168 to 60/168 on six worlds.

## The wall and its cause

Getting into the Nether is the biggest loss in the funnel (sprint 50241337631, cap 288,000: 85 bots with the kit, 50 in the Nether). Counted on the ledgers of three switch-off races (168 bots, 6 worlds), with a new `cast-site none near` note: 39 bots had lava within 48 blocks and passed over every landing beside it. In every report the only rule that refused was `cast::spent` (the pool, as seen, holds fewer sources than the frame has cells left), with `refused` 0. A "look closer" option (dropped, below) showed the bots were already 1.4 to 3.7 blocks from that lava: the pool reads short from beside it, because memory keeps a source only with an open face, and a lake's sources under its surface are never counted. Those bots tunnelled away; of the 23 in the first two races, 8 never cast and 6 lost 8,000 to 35,000 ticks before casting elsewhere or back at the same lava.

## What changed

- `crates/plan/src/cast_site.rs`: `choose_cast_site(&CastView, &CastSiteRules) -> CastChoice`, a pure function pricing a seen pool of a frame's sources (its walk and stairs) against the blind descent (its stairs and the search at depth); `pool_short(seen, left, unseen)`, the pool rule as a pure function. Unit tests on hand-built views.
- `config/cast_site.toml`: every weight with its source; `enabled = true`; `unseen_sources = 7` (three seen sources cast a frame of ten).
- `crates/plan/src/cast.rs`: `spent_with` applies `pool_short` in `site_choice_report` (with the switch off, `unseen` is 0, the old rule; `cast::spent` is unchanged for its other users). `SiteReport` gains `refused`, `spent` and `pool` (the old `refused_or_spent` stays).
- `crates/plan/src/lib.rs`: `cast_task` asks `cast_site_choice` (a `cast-site seen|descend <ticks>` note each time) and notes `cast-site none near: <report>` whenever lava within 48 has no site.

## Evidence (all from spawn, cap 72,000, 14 bots a lane, worlds typecraft, cold, badlands, jungle, pale-garden, far-fortress)

| | off: 50244811648 + 50248660807 + 50273666540 | on: 50283974023 |
|---|---|---|
| bots | 168 | 168 |
| iron_kit | 127 | 135 |
| nether | 50 (39% of kit) | 60 (44% of kit) |
| fortress | 8 | 15 |
| bots passing lava near over | 39 | 10 |
| bots casting | 64 | 73 |
| casts failed | 8 | 17 |

Against the same commit with the switch off, at the same 2 lanes a world (50294994851, 8c6942f0, 168 bots): iron_kit 140, nether 51 (36% of kit), fortress 10, spawner 1; bots passing lava near over 45; bots casting 76; casts failed 29 of 131 (22%). On: 17 of 114 (15%). So the extra failed casts against the earlier off races were not the switch: on the same commit fewer casts fail.

No passing step dropped beyond noise: iron_kit 135 on against 140 on the same-commit off arm is before the switch can act (the cast follows the kit).

## Tried and dropped (agents/lead/JOURNAL.md on the fleet branch)

- The far seen pool before the descent alone (races 50246747832, 50258313810): it changed the choice in 2 of 84 bots; nether 26/84 against 27/84. Kept as one row of the choice.
- "Look" at lava near whose pool read short (races 50259824601, 50269080824): 53/168 against 50/168, its looks ended at once beside the lava and its give-ups refused later sites.

## Unverified

- At cap 72,000 only. The same head at the sprint's cap of 288,000 on the sprint's 6 worlds is running (request 1037) as the pair of sprint 50291155715 (main).
- `unseen_sources = 7` is one value, not swept.
