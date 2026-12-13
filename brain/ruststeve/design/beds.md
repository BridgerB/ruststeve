---
title: Beds
description: How the bot sleeps (plan::bed, issue 79) - wool from a seen sheep, the bed crafted by the needs planner, placed at dusk ahead of the hut and the dig-in, used and slept in by the jar's rules, up again when the server says the night will not pass, the skip counted and the bed dug up in the morning, and the respawn point judged after a death.
type: reference
tags: [plan, bed, sleep, night, respawn, wool, sheep]
aliases: [bed, beds, sleep, sleeping, plan::bed, BedRules, Beds, bed_night, bed_day, bed_morning, respawn point, set_spawn, players_sleeping_percentage, sleep.players_sleeping, LeaveBed, STOP_SLEEPING, wool, sheep]
status: draft
lastUpdated: 2026-12-13
verifiedAgainst: ruststeve@8491a696
sourceRefs:
  - "ruststeve:crates/plan/src/bed.rs#pub fn spot(w: &World, rules: &BedRules) -> Option<(Cell, Cell, f64)> {"
  - "ruststeve:crates/plan/src/bed.rs#pub fn monsters_near(w: &World, head: Cell, rules: &BedRules) -> Vec<i32> {"
  - "ruststeve:crates/plan/src/bed.rs#pub fn sleep_count(w: &World, since: u64) -> Option<(i32, i32)> {"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_morning(&mut self, w: &World, tick: u64) -> Option<crate::Task> {"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_respawn_watch(&mut self, w: &World) {"
  - "ruststeve:config/bed.toml#monster_reach_xz = 8.0"
  - "ruststeve:config/bed.toml#sleep_from = 12523"
  - "ruststeve:config/bed.toml#wool_index = 18"
  - "ruststeve:crates/plan/tests/beds.rs#fn a_night_that_will_not_pass_gets_the_bot_up_to_shelter() {"
  - "ruststeve:config/bed.toml#enabled = true"
  - "ruststeve:crates/sim/src/bed.rs#pub(crate) fn on_bed_use(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {"
  - "ruststeve:config/moments.toml#id = \"z01-bed-sleep\""
  - "ruststeve:crates/plan/src/bed.rs#pub fn carve(w: &World) -> Option<(Cell, usize)> {"
  - "ruststeve:crates/plan/src/bed.rs#pub(crate) fn bed_by_day(&mut self, w: &World, tick: u64) -> Option<crate::Task> {"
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
- **At every choice, by day** (`Plan::bed_by_day`, in `Plan::decide` after `bed_anywhere`; director, Dec 5): three wool held craft the bed, inside the dusk margin too (a craft is a few dozen ticks); otherwise `bed_day`'s hunt of a sheep seen. Before, the bed was asked only in the wood gather and once mining, and 2 of 16 bots had a bed by the first dusk (races 47531678868 to 47542456816). "bed: the bed's step at the goal's choice". A food hunt of an unsheared sheep picks up its wool too (`Plan::bed_food_wool`, "bed: the food hunt of sheep ... picks up its ... too").
- **The craft, by day**: three wool of one colour, then the needs planner's row for the bed (planks, a table placed or near, the bed at the table), at most `crafts` begun. "bed: craft ...", "bed: craft given up". A table is kept back from `carry_table` for the bed only while `bed::bed_makeable` says the pack makes it (planks, or a log to cut them; the needs planner's step with a table counted near); three wool and no wood let the table go along, noted "bed: the table not kept, no wood for the bed" (`Beds::tables_let_go`; G4 wall 18: typecraft race 47285061796 left every table behind, the Nether kit's too, and its Nether lineage ran out of pickaxes).
- **At night** (`night.rs`: a bed held or placed comes before the hut and the dig-in, `Phase::Bed`; and wherever the dark finds the bot, `Plan::decide` asks `bed_anywhere` first: "bed: dark, a bed held or placed"): a spot (`bed::spot`: a foot cell and the head beside it in any of the four facings, the idle look turned to it (`Beds::face`), both air, free over both, full floor under both, no lava beside, out of the body, in reach; with none, `bed::carve` digs one out beside the feet, at most `CARVE_DIGS` blocks a night, "bed: a spot dug out": the dark finds miners on stairs), the look settled (a window left open closed, "bed: a window left open closed", and the wait capped at `settle_cap`), the bed placed on the floor's top; then used on its head once dark with no monster seen in the server's box. Asleep is the server's sleeping pose; a refusal is read off the action bar. With fewer asleep than needed (`leave_unless_skipping`) the bot gets up (`Act::LeaveBed`, `player_command` STOP_SLEEPING) and shelters; the respawn point stays at the bed. Notes: "bed: place", "bed: placed at", "bed: use at", "bed: asleep at", "bed: refused (<key>)", "bed: monsters near", "bed: the night will not pass", "bed: none tonight". The night's tries (`tries`) are capped only between tries: a use in flight is waited for (race 47554360671: the cap gave up on the use's own step and the bot, asleep, was walked out of bed).
- **The morning** (`Plan::bed_morning`): a wake before 1,000 is a skipped night ("bed: woke, the night skipped"), else "bed: woke at dawn"; the bed dug at its head and carried on (`pick_up`), or left after `pickup_ticks`. The bed at the work (issue 81, `plan::spawn_bed`, note `death-recovery`) is put down only with a second bed or three spare wool: a lone bed is carried for the night, where the dark finds the bot ("bed at the work: a lone bed carried for the night"; 3 of 4 work beds were out of reach at night), and with wool to spare a second bed is crafted to carry ("bed: a second bed to carry, from wool held"). It is never picked up: `Plan::spawn_bed_keeps` leaves it standing with its respawn point, and at dusk within 48 blocks it is the night's bed (`Plan::spawn_bed_night`).
- **After a death** (`Plan::bed_respawn_watch`, every tick): the body's place against the bed that set the respawn point: "bed: respawned at the bed", "away from the bed", or "with no bed set" (dug up since).
- The run's counts close the ledger: "beds: wool hunts, crafts, placings, uses, sleeps, skipped, refusals, left, picked, respawns at the bed, away".

## The switch and the parity rows
- `config/bed.toml` `enabled` (on when absent) is the judge's off arm: off, `bed_day` hunts and crafts nothing ("bed: beds off", once a run), `bed_anywhere` and `bed_wanted` say no, and no wool or table is kept for a bed. Main with beds off stands for "the previous commit" (beds and night mining, issue 81, both merged).
- The model plays a use on a bed (`sim::bed`, `Sim::on_bed_use`): the jar's order above, the pose and the sleeping pos in the player's entity data, the bed occupied, and the sleep count told ("sleep.skipping_night", or "sleep.players_sleeping a n" when the level needs more: `Sleep::needed`, which a case takes from its recording, #176: a race's server holds every bot of the race, "1 of 9"). A move more than a block from the tick's first good place is sent back to the bed (`handleMovePlayer` while asleep). The night and the wake (#176; javap probes 49080446082, 49081135575, 49081655846, 49082365739, 49091730555): a bed item is laid facing the look with its head beyond the foot (`BedBlock.getStateForPlacement`, `setPlacedBy`); `Sim::tick_sleep` counts the sleep to 100 and, when enough sleep, moves the clock to the next multiple of 24,000 (`ClockTimeMarker.resolveTimeToMoveTo` to the `wake_up_from_sleep` marker) with a `set_time`, then wakes; the bed rule wakes a sleeper at dawn; the client's STOP_SLEEPING wakes one (`handlePlayerCommand`). `Sim::wake`: the wake animate (2), the bed not occupied, pose standing, sleeping pos cleared, the stand-up place (`BedBlock.findStandUpPosition`'s offsets round the head then over it, each through `DismountHelper.findSafeDismountLocation`) facing the bed, sent as a teleport. The weather's reset at the skip is not modelled.
- Parity rows (`config/moments.toml`, a row's `time` is `time set` in real and the model's clock; timed rows run alone and last): `z01-bed-sleep`, a white bed on a stone floor at 14,000, used on its head, asleep; `z02-bed-zombie`, the same with a zombie (no AI) 3 east of the head at normal difficulty, refused `not_safe`. The class compares `asleep` and `bed_said` (the last bed refusal's key).

## Limits
- Shearing is not built (shears cost 2 iron, none early): wool comes from kills only. While a bed is wanted the drop rule's junk list loses every wool (`bed::wool_kept`, "bed: wool kept off the junk list").
- **Sheepless seeds**: on badlands and cold no bot saw a sheep (race 46834626744); the server's nearest sheep are 424 (badlands) and 215 (cold) blocks from the spawn (probe 46971908656). A capped explore look for sheep after the first stocking (8 walks) found none in 26 walks on cold and never walked on badlands, and was reverted (race 47030423050). Wool from string, shears and a village's beds are not built either (docs/problems/beds.md wall 1).
- Rain and thunder darken the sky earlier; the bot waits for the clear-weather dark and takes the server's word.
- The bed is placed bare; with a monster seen near, the hut or the dig-in takes the night instead.
