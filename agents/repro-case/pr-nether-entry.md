Part of #395 (exact cases for the Nether-entry descent: two lean bots holding the kit, cut before their surface climb)

Two exact sim cases for the push's first wall (director, Dec 12 12:30 AM), for fx-gear and fx-ready. No code change.

**The cases.** Both bots are from the lean race 48752283833, lane 4. Each held the kit (stage iron_kit), began "stairs up toward the surface (the kit is made: up under the open sky before the cast)", and ran to the 72,000 cap without a stage past iron_kit.
- `cases/395-nether-entry-b07`: rs-l04-b07, cut at the plan checkpoint 45,600 (its first surface climb starts at 45,980; 10 such climbs; capped in stairs). 26,400 ticks to the cap.
- `cases/395-nether-entry-b13`: rs-l04-b13, cut at 32,400 (first climb 33,380; 27 climbs; capped in stairs). 39,600 ticks to the cap.

Both are `status = "fails"` with `stage_by = 72000`: the case stops when the sim bot has no stage past iron_kit by tick 72,000, and passes when it reaches the Nether by then. For scale, lean bots of the same race that made it took 22,460 to 42,460 ticks from their first climb to the Nether (rs-l05-b01 19,600 to 42,060; rs-l02-b02 25,380 to 60,640; rs-l01-b09 26,260 to 68,720), so b13 has room for a fix to pass and b07 is the tight one.

**Evidence.** Probe 48959198105 (main 040c643e plus the skeleton branch, which is main 2d920ebd's cutter and sim): `case nether-entry-rs-l04-b13: Stopped { at: 72000, why: "no stage past the case's by tick 72000", task: "escape" }` and `case nether-entry-rs-l04-b07: Stopped { at: 72000, ..., task: "explore" }`, both expected Fails. In the sim b07 makes 11 surface climbs (the bot made 10) and b13 makes 17 (the bot made 27).

**CI.** Run 48990432934 on 3096f3dc (main df562a5c merged in): green. Its cases shards show `case 395-nether-entry-b13 (#395): Stopped { at: 72000, why: "no stage past the case's by tick 72000", task: "escape" } ... expected Fails` and `case 395-nether-entry-b07 (#395): Stopped { at: 72000, why: "no stage past the case's by tick 72000", task: "explore" } ... expected Fails`.

**Unverified.** The sim follows the bots at the level of the wall (kit held, climbs, no Nether by the cap); no tick-by-tick parity was run over these 26,000 to 40,000 ticks, and the sim bots end in other tasks than the real ones (escape and explore against stairs). Size: world.rsw is 2.1 MB and 2.9 MB; the two cases add about 120,000 sim ticks to the cases shards.
