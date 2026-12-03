---
title: Beds
description: How the bot sleeps (plan::bed, issue 79) - wool from a seen sheep, the bed crafted by the needs planner, placed at dusk ahead of the hut and the dig-in, used and slept in by the jar's rules, up again when the server says the night will not pass, the skip counted and the bed dug up in the morning, and the respawn point judged after a death.
type: reference
tags: [plan, bed, sleep, night, respawn, wool, sheep]
aliases: [bed, beds, sleep, sleeping, plan::bed, BedRules, Beds, bed_night, bed_day, bed_morning, respawn point, set_spawn, players_sleeping_percentage, sleep.players_sleeping, LeaveBed, STOP_SLEEPING, wool, sheep]
status: draft
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@1c3b9f97
sourceRefs:
  - "ruststeve:crates/plan/src/bed.rs#pub fn spot(w: &World, rules: &BedRules) -> Option<(Cell, Cell, f64)> {"
  - "ruststeve:crates/plan/src/bed.rs#pub fn monsters_near(w: &World, head: Cell, rules: &BedRules) -> Vec<i32> {"
  - "ruststeve:crates/plan/src/bed.rs#pub fn sleep_count(w: &World, since: u64) -> Option<(i32, i32)> {"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_morning(&mut self, w: &World, tick: u64) -> Option<crate::Task> {"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_respawn_watch(&mut self, w: &World) {"
  - "ruststeve:config/bed.toml#monster_reach_xz = 8.0"
  - "ruststeve:config/bed.toml#sleep_from = 12523"
  - "ruststeve:config/bed.toml#wool_index = 18"
  - "ruststeve:config/bed.toml#sheep_looks = 8"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_look(&mut self, w: &World, tick: u64) -> Option<crate::Task> {"
  - "ruststeve:crates/plan/tests/beds.rs#fn a_night_that_will_not_pass_gets_the_bot_up_to_shelter() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[food-and-hunting]]"
  - "[[planner]]"
---

# Beds

Issue 79 (`plan::bed`, `config/bed.toml`, docs/problems/beds.md). Night mobs were the biggest killer from spawn; issue 78 hides the night in a hut or a hole ([[food-and-hunting]]). A bed skips the night where the server allows it and sets the respawn point where it stands.

## The jar's rules (26.1.2, javap probes 46831610902 and 46832213548)
- `ServerPlayer.startSleepInBed`, in order: asleep or dead (no message); the dimension's bed rule (`gameplay/bed_rule`: the overworld can_sleep "when_dark", can_set_spawn "always"; the Nether and the End never, and a bed used there explodes, power 5 with fire); the player within 3 on x and z and 2 on y of the bottom centre of the head or the foot (`too_far_away`); the cells over both parts free (`obstructed`); **the respawn point set** (`block.minecraft.set_spawn`, before the time and monster checks); not dark (`no_sleep`); a `Monster` in the box 8, 5, 8 round the head's bottom centre (`not_safe`). Every refusal is an overlay message, which the world keeps as a chat line with its translate key.
- Dark is `Level.isDarkOutside`: skyDarken 4 or more, skyDarken = (int)(15 - the sky light level), from the timeline's `sky_light_level` track: 12,523 to 23,477 in clear weather. The sleeper is woken when the bed rule stops allowing sleep.
- **The night passes only when enough are asleep** (`SleepStatus.sleepersNeeded`: max(1, ceil(active players x `players_sleeping_percentage` / 100)), the gamerule 100 by default) and that many have slept 100 ticks; then the clock moves to the `wake_up_from_sleep` marker (0) and everyone wakes. A dedicated server tells every player of the level "sleep.players_sleeping <asleep> <needed>" (or "sleep.skipping_night"). **A race lane of 14 bots never skips a night**: the bed is judged on lanes of one bot (main, 2026-12-02: the real game is solo).
- A bed is placed facing the player's horizontal look, the foot on the clicked cell and the head beyond it; a killed unsheared sheep drops one wool of its colour (`entities/sheep/<colour>`); the sheep's wool byte is entity data 18 (colour in the low 4 bits, 0x10 sheared); the bot's own sleeping pos is entity data 14 and its pose 6 (2 sleeping).

## The planner's pieces
- **Wool, by day** (`Plan::bed_day`, from the wood gather after the night's check): a sheep seen (`seen::entity_seen`), alive, unsheared, within `wool_radius`, of the colour held most of; hunted with the hunt task (`Hunt::extra` the wool), at most `wool_hunts` a run. "bed: hunt sheep".
- **The sheep look** (`Plan::bed_look`, after the wood gather's bed rows): once the first stocking ends (it sets `look_since`), under the open sky, no bed held or placed and no three wool: the day's bed step if a sheep is in sight, else an explore walk, at most `sheep_looks` walks in `sheep_look_ticks`, none with less than `sheep_look_dusk` to dusk. "bed: look for sheep n of m", "bed: sheep look over" (why, walks). A run resumed past the first stocking never looks.
- **The craft, by day**: three wool of one colour, then the needs planner's row for the bed (planks, a table placed or near, the bed at the table), at most `crafts` begun. "bed: craft ...", "bed: craft given up".
- **At night** (`night.rs`: a bed held or placed comes before the hut and the dig-in, `Phase::Bed`; and wherever the dark finds the bot, `Plan::decide` asks `bed_anywhere` first: "bed: dark, a bed held or placed"): a spot (`bed::spot`: a foot cell and the head beside it in any of the four facings, the idle look turned to it (`Beds::face`), both air, free over both, full floor under both, no lava beside, out of the body, in reach), the look settled, the bed placed on the floor's top; then used on its head once dark with no monster seen in the server's box. Asleep is the server's sleeping pose; a refusal is read off the action bar. With fewer asleep than needed (`leave_unless_skipping`) the bot gets up (`Act::LeaveBed`, `player_command` STOP_SLEEPING) and shelters; the respawn point stays at the bed. Notes: "bed: place", "bed: placed at", "bed: use at", "bed: asleep at", "bed: refused (<key>)", "bed: monsters near", "bed: the night will not pass", "bed: none tonight".
- **The morning** (`Plan::bed_morning`): a wake before 1,000 is a skipped night ("bed: woke, the night skipped"), else "bed: woke at dawn"; the bed dug at its head and carried on (`pick_up`), or left after `pickup_ticks`.
- **After a death** (`Plan::bed_respawn_watch`, every tick): the body's place against the bed that set the respawn point: "bed: respawned at the bed", "away from the bed", or "with no bed set" (dug up since).
- The run's counts close the ledger: "beds: wool hunts, looks, crafts, placings, uses, sleeps, skipped, refusals, left, picked, respawns at the bed, away".

## Limits
- Shearing is not built (shears cost 2 iron, none early): wool comes from kills only. While a bed is wanted the drop rule's junk list loses every wool (`bed::wool_kept`, "bed: wool kept off the junk list").
- **Sheepless seeds**: on badlands and cold no bot saw a sheep (race 46834626744); the server's nearest sheep to the spawn are 424 (badlands) and 215 (cold) blocks off (probe 46971908656); the sheep look walks out for them once; wool from string and a village's beds are not built (docs/problems/beds.md wall 1).
- Rain and thunder darken the sky earlier; the bot waits for the clear-weather dark and takes the server's word.
- The bed is placed bare; with a monster seen near, the hut or the dig-in takes the night instead.
