# Issue 76: the bow against mobs

**Status: open.** The bow (`plan::bow`, issue 20) shoots only End crystals. This file holds #76's walls: skeletons, blazes, ghasts and endermen shot at range instead of closed in on. The jar's numbers are in `config/archery.toml`, with their sources.

## Needs
A `ranged` foe the melee loop cannot reach, a blaze in flight, and a ghast are shot with the bow, led by their seen velocity over the arrow's flight. Arrows are counted, recovered where safe and refilled from skeleton drops. The bow's wear is read. Every shot, hit, miss, kill and pickup writes a ledger note.

## Done (world terms)
- Parity rows `b01-bow-still` (a stationary target) and `b02-bow-walk` (a target crossing at 4 b/s): both hit, in real and in sim.
- From fortress snapshots whose bot holds a bow (wall 1), two 8-lane races on this branch and two on the previous commit. The rods stage's median ticks are lower here, and fight deaths are no higher, pooled. Arrows per blaze kill are reported. The bow kit's overworld cost is reported on a full cold run.

## Risks
- A draw stands still in the open. It needs no creeper near, health over the danger line, and no melee foe pressing.
- Lanes from one snapshot are correlated (lava-portal.md wall 3), so the fortress snapshots come from two worlds.
- The bow kit adds overworld time: it could buy faster rods with a slower overworld, unseen unless it is counted.

## The jar's answers (probe 46171938966, 76-measure)
- **Health:** skeleton, stray and wither skeleton 20; bogged 16; blaze 20; ghast 10; enderman 40.
- **Arrow damage:** `ceil(|v| x 2.0)`. A full draw (power 1.0, 20 ticks) leaves at 3.0, so 6 at launch and 5 once drag takes it under 2.5. The full-draw crit adds `nextInt(damage / 2 + 2)`.
- **Hits per kill:** about 4 for 20 health, 3 for bogged, 2 for a ghast.
- **The bow's wear:** each shot costs 1 durability.
- **Pickup:**
  - the bot's own arrows are ALLOWED; a skeleton's never are;
  - a stuck arrow can be collected 7 ticks after it lands (`shakeTime`);
  - it despawns after 1,200 ticks in the ground.
- **Loot:**
  - skeleton, stray and bogged drop 0 to 2 arrows;
  - a skeleton's bow drops only when a player recently hit it, at its slot's chance (expected 0.085);
  - a blaze drops 0 to 1 rod, only when killed by a player.
- **Motion:** the server sends moves every update interval, and `SetEntityMotion` as well, but after friction, so the velocity is taken from the moves.

## Walls

### 1. No fortress bot holds a bow (probe 46171938966, the snapshots' player files)
- **Seen:** no fortress snapshot holds a bow, arrows, string, feathers or flint.
  - Checked: race-45337739022 fortress lanes 0 to 2 and its spawner lane 0, far-fortress race-46140744043 lane 3, and race-44678197603 lane 0.
  - The main line's fortress (lane 0, commit 3079a6bb, tick 8,540, the Nether at (50.9, 64, 95.5)) holds iron armour, an iron sword, 2 stone pickaxes, flint and steel, 13 sticks, 8 gravel, 2 water buckets and 10 meat.
- **Structural cause:** the bow kit is made only in the end kit (`end_portal.rs` `KitPhase::Bow`, issue 20), after the Nether. Nothing before the Nether wants string or feathers.
- **Needs:**
  - a bow and arrows in the kit before the Nether;
  - fortress snapshots taken from bots that hold them;
  - the done condition's races judged on those snapshots, both arms holding a bow.
- **Done, in world terms:** a fortress snapshot whose bot holds a bow and at least 16 arrows, on two worlds (typecraft and one of #69's seeds).
- **Status:** open. The director approved the kit at about 11:35 AM Denver, on these terms:
  - spiders and chickens only when seen;
  - gravel only when seen exposed (the shared helpers, no scan);
  - ledger notes, and a cost count in ticks;
  - the overworld cost reported on a full cold run.

### 2. An arrow never hurts an enderman (javap, probe 46171938966)
- **Seen:** the jar's code never lets an arrow damage an enderman.
  - `EnderMan.hurtServer` sends any source in `#is_projectile` (arrow, trident, mob_projectile, the fireballs, wither_skull, thrown, wind_charge) to the teleport branch. It never reaches `Monster.hurtServer`.
  - It tries `teleport()` up to 64 times, and returns true with 0 damage on the first success. `AbstractArrow.onHitEntity` returns early for an enderman, so the arrow flies on.
  - If all 64 tries fail, the arrow is deflected (`ProjectileDeflection.REVERSE`, speed x0.2).
  - The enderman's health never changes.
- **Decision:** an enderman is never shot. The issue's "an enderman never looked at, shot from below the eyes" is answered by the jar: a shot can only make it jump within about 32. An enderman's box on a shot's line is treated as a block, so no arrow is spent on one by accident.
- **Status:** decided from the jar; nothing to race.

### 3. An arrow does not return a ghast's fireball (javap, probe 46171938966)
- **Seen:** an arrow can hit a ghast's fireball but cannot turn it.
  - The ghast's fireball is in `#redirectable_projectile`, so an arrow can hit it.
  - Its `Entity.deflection` is NONE (only `#deflects_projectiles`, the breeze, deflects), and `AbstractHurtingProjectile.hurtServer` returns false. The arrow bounces back at x0.2, and the fireball flies on unchanged.
  - A blaze's small fireball is not redirectable at all.
- **A strike does return one** (probe 46173097642): `Player.attack` calls `Player.deflectProjectile`, which deflects a `#redirectable_projectile` along the player's look (`AIM_DEFLECT`, the player its new owner, `accelerationPower` 0.1). A blaze's small fireball cannot be returned at all.
- **Decision:** no arrow is ever shot at a fireball. A ghast (10 health, 2 hits) is shot directly. Returning its fireball is a strike's job, a melee move, and not part of this issue's shooting.
- **Status:** decided from the jar.

### 4. The bow kit finds no string (snapshot races 46185738159 and 46185740825, 503c6c20, 2 lanes x 4 bots each)
- **Seen:** no bot made a bow, on either world.
  - **typecraft**, from the `ready` snapshot (race-45128866973 lane 6):
    - every one of 8 bots began the kit under the open sky by day ("bow kit: begun");
    - every one ended it with "no more walks" after 12 walks;
    - 0 string of 3, 0 to 4 feathers, 0 cobwebs, 0 to 4 gravel;
    - the kit took 1,526 to 4,130 ticks a bot.
    - Of 44 kit hunts, 2 were spiders (both lost from sight). The rest were chickens.
    - Lane 1 reached the fortress (snapshot-fortress lane 1) with no bow.
  - **far-fortress**, from the `gear` snapshot (race-46127598383 lane 2):
    - all 4 bots that reached the kit began it at dusk (ticks 5,720 to 6,220);
    - all 4 ended it at once with "bow kit: night" (0 ticks, 0 walks).
- **Structural cause:** string has two sources before the Nether, spiders and cobwebs, and the kit looks for both only on the surface by day, where neither is common. It ends at night, which is when surface spiders spawn. The bots' earlier cave time, where cave spiders and mineshaft cobwebs are, is not used.
- **Cost:** 1,500 to 4,100 overworld ticks a bot, bought nothing.
- **Needs:**
  1. String from anywhere before the Nether: any spider or cave spider the defend kills is a string source, its drops picked up; a cobweb seen exposed in a cave is cut (hand or sword, 1 string, jar).
  2. The kit at `ready` takes the night's spiders while the bot is armoured and over the danger line, with a hut to fall back on, as E8's end kit does.
  3. A clock that ends the kit early once string is clearly not coming.
- **Done, in world terms:** most bots that reach `ready` hold a bow, on two worlds, and the kit's ticks are counted.
- **Status:** open. Both races were cancelled at 1:45 PM Denver, because no-bow fortress snapshots cannot judge the done condition.

### 4b. String and gravel run out; under ground the kit never begins (snapshot races 46199999350 and 46200001709, 91501109, 2 lanes x 1 bot each, cap 24,000)
- **Seen:** no bot made a bow; 0 deaths, every bot ended at the cap.
  - **typecraft**, from the `ready` snapshot (race-45128866973 lane 6): both bots began the kit (ticks 180 and 500).
    - Lane 0 killed a spider and picked up its string at 3,760 ("bow kit: pick up String ... string from a kill"): 1 string of 3, the only string in the race. Its kit then stopped after "look 9 of 12" at 4,520 with no closing note: the explore walk took it under ground, `bow_kit_task` returned `None` there without a word, and the flow climbed stairs ("the kit is made: up under the open sky before the cast") to the cap.
    - Lane 1 ended "no string in sight for 3014 ticks" at 3,500: 0 string, 0 night hunts, 0 cobwebs.
    - Gravel: both bots met "Gravel at ... refused (no walk (route Some(Partial)))". Lane 0 cut one gravel at 2,040, and at 2,820 the row ended "gave up: dig-gravel would be a trip" with gravel 1 and flint 0: the row planned 4 flint for its 6 feathers, so it asked for 3 more gravel mined instead of redigging the one held.
  - **far-fortress**, from the `gear` snapshot (race-46127598383 lane 2): 0 "bow" lines in either ledger. Lane 0 spent its run under ground (water, the bank, a bucket), noted "not ready (no way up to the surface: on to the cast as it is)" at 10,960 and went into the Nether at 22,960 (ready, iron_kit and nether all counted then). The kit ran only under the open sky, so it never began. Its one ghast, at the Nether's door, put a fireball 5.9 off.
- **Structural cause:** the kit's string plan took sources in a fixed order (pickup, the nearest spider or chicken, then cobwebs), and only under the open sky by day, so the richest sources, a mineshaft's cobwebs and a spawner's cave spiders, were never weighed; the row planned flint from gravel not yet mined; and the kit had ends that wrote nothing (under ground, and the flow's "ready" and "not ready").
- **Fix (lead-76, this commit):**
  1. **String by expected yield** (`bow_kit::rank_string`): every seen source ranked, cobwebs first (1 string each, sure, no fight: the jar's `blocks/cobweb.json`; the win line's string came from the stronghold's), then cave spiders by a seen spawner (`spawner_near` 8), then any spider (0 to 2, mean 1: `entities/spider.json`). Each pick is noted "bow kit: string source <class>" with its expected yield. Only cobwebs and spawners seen with a face to the air count (no X-ray).
  2. **Cobwebs on the way down**: after the kit, until the Nether, a seen cobweb is cut ("bow kit: cobweb on the way"), and with 3 string the bow is made where the bot stands through the win line's room row (`end_portal::BOW_ROOM_ROW`, no trip for wood).
  3. **Gravel**: a seen block with no walk is dug toward through the rock, as the win line's room does for its cobwebs ("bow kit: dig toward the Gravel at"); the arrows are planned from the flint and gravel held (`fed_feathers`), so one gravel asks one flint, redug.
  4. **Under ground**: the kit begins and runs on what is in sight; with nothing in sight it notes "bow kit: paused under ground" once and the flow climbs; "bow kit: resumed under the open sky" when it is back.
  5. **Every end writes its reason**: the flow's "ready" and "not ready" and leaving the overworld close the kit with its note (`Plan::bow_kit_close`).
- **Not yet judged:** on a race. The give-up clock is unchanged (`string_wait` 3,000, data).
- **Done, in world terms:** as wall 4.

### 4c. The give-up clock ends the kit by day, before the spiders spawn (snapshot races 46206314545 and 46206316778, e21f22c8, 2 lanes x 1 bot each, cap 24,000)
- **Seen:** no bot made a bow; 0 deaths, every bot ended at the cap. Against the 91501109 pair, wall 4b's flint fix worked: both typecraft bots dug toward gravel they had no walk to, and lane 0 redug 2 flint and made **8 arrows** at 3,040, the first before the Nether on #76 (it reached the Nether at 18,780 with them and no bow). Lane 1 redug 14 times for no flint (1 in 10 a try).
  - String: 0 ranked picks (no cobweb or spider seen by day). Both kits ended "no string in sight for 3033 / 3243 ticks" at 3,300 and 3,460, by day; 0 night hunts.
  - After its kit, lane 1 picked up string from kills 3 times (15,120 and 16,480) and ended with 2 of 3.
  - far-fortress: both bots stranded in water (lane 1's kit began under ground and paused at 8,900, the wall 4b path). That stranding is #71's (Swimming) wall, recorded there by the director; not #76's.
- **Structural cause:** the give-up clock ended the kit by day, about 3,000 ticks in. Surface spiders spawn at night, so the kit's night hunt, built for them, never ran.
- **Fix (main's decision, 6:19 PM Denver):** when the give-up clock runs out by day with the day's clock known, the kit does not end. It notes "bow kit: waiting for the night", runs the day's other steps (feathers, flint) with no walk out, and at dusk runs the existing night hunt under its guards (iron armour worn, health over the danger line, no creeper within the flee radius, the hut its held retreat; no roaming for spiders), noted "bow kit: night hunt begun" with the guards' state. Bounds, from the jar's day timeline: `dusk_wait` 12,542 (a whole day's light) and `night_budget` 10,918 (dusk to dawn). With no string by dawn or the budget, "bow kit: night hunt over (...)" and the kit ends "the night gave no string": the bot goes on without a bow. With 3 string the hunt is over and the bow is made.
- **Not yet judged:** on a race.
- **First race of 4c (46212315589, typecraft, 156fadf1): the wait never started.** Both kits ended "no string in sight for 3025 / 3147 ticks" at 4,000 and 3,380 as before: both bots were under ground at that tick, lane 0 standing on gravel at y 66 in its "dig toward the Gravel" (5 tries), lane 1 at y 65 after its gravel cut, and the wait asked for the open sky. The day clock was known (day time 9,358; "night fell" at 6,620). Fix: the wait starts under ground too; the flow climbs to the sky, and the night hunt itself still runs only under the sky. Test `under_ground_at_the_clock_the_wait_still_starts`.
- **The director's term (7:12 PM Denver):** the climb to the sky belongs to the wait, by day. Still under ground with no hut when dusk is near or past, the bot does not climb into a dark surface: "bow kit: night up refused (dark, no hut)", it stays put, and at dawn "bow kit: night hunt over (dawn, under ground, no hut)" ends the kit "the night gave no string". Test `under_ground_with_no_hut_when_dark_the_climb_waits_for_dawn`.
- **Main's refinement (supersedes the term above):** the term alone could cancel the night hunt every time, the bot often being still under ground at dusk. So under ground by day the wait starts the climb early enough to be up before the dusk margin (`DUSK_MARGIN` 1,200): its eta is the blocks up to the feet height last seen under the open sky (memory, not the column's unseen blocks) times `climb_block_ticks` 90 (race 46212315589 lane 1: 19 blocks in 1,640 ticks). It notes "bow kit: climbing for the night (eta N, dusk at 12542)" once and the flow's stairs climb. Only when the eta does not fit before the margin, or the dark has come with the bot still down, does it note "bow kit: night up refused (dark, no hut)" and stay put; the dawn after that dark ends the kit "the night gave no string". Tests `early_enough_the_wait_climbs_and_the_night_hunt_runs`, `too_late_to_be_up_before_dark_the_wait_stays_down_for_dawn`.
- **Race of 9468f1ec (46220686534 typecraft, 46220689423 far-fortress, cap 24,000):** 4/4 at the cap, 0 deaths, bow 0/4. Typecraft lane 0 made **16 arrows** (flint from 14 gravel cut or dug toward); its kit ran to dusk without the give-up clock, built a hut, one night hunt, and ended "night, no hut" at 6,900 (the hut failed). Typecraft lane 1: "waiting for the night" at 4,180 (day 10,118), "climbing for the night (eta 0 ...)" from a stale sky height (y 68; the land rose to y 77), then at 5,080 the wait's day steps dug toward gravel and took it back down; "night up refused" at 5,860 and 11,800 ticks idle under ground to dawn. far-fortress lane 1: the wait began at night (day 16,200) under ground, refused at once, 7,400 ticks idle to dawn. Night hunts by the wait: 0.
- **Three faults, fixed (director's go; main's yes on 2):**
  1. **The wait's day steps dug.** While waiting, only the make, pickups lying in sight and the climb run; a cobweb or gravel dig is held back and noted "bow kit: dig held back by the night wait (<block> at <cell>)", once a cell.
  2. **A refusal sat out the night.** "night up refused (dark, no hut)" now ends the kit at once, "the night gave no string (dark, under ground)", and the run goes on.
  3. **The eta read a stale sky height.** The eta now reads the bot's own column as seen (`bow_kit::column_up`: the top solid block over the head within `SKY_CHECK` 48, every one of them seen by a source; leaves and logs count as sky as in `open_sky`). With a solid block up there that no source sees, the longest climb is assumed (48 blocks, 4,320 ticks), so a refusal comes early.
  Tests: `the_night_wait_holds_back_a_dig_and_notes_it`, `under_ground_with_no_hut_when_dark_the_kit_ends_at_once`, `too_late_to_be_up_before_dark_the_kit_ends_with_no_climb`, `when_the_land_rises_under_the_bot_the_eta_reads_the_column_not_the_stale_height`, `early_enough_the_wait_climbs_and_the_night_hunt_runs`.

### The string wall, read from the files (races 46220686534 and 46220689423, 9468f1ec; asked by main)
- **The day spider hunts (typecraft lane 0, the only bot that hunted spiders):** all three failed the same way, with **0 swings**: the hunt found a way at its start (`Hunt::reachable`), then lost it.
  - Spider 131: seen at 32 off from 380 ("spider#131 appeared at 32", facing at 27 to 33 to 880, "gone" at 980). Hunted at 760, 26 off: "end #7 hunt after 60 ticks: hunt failed: NoPath (not again for a while)" at 820.
  - Spider 589: hunted at 2,000, 43 off: "end #14 hunt after 40 ticks: hunt failed: NoPath" at 2,040.
  - Spider 875: hunted at 4,180, 33 off: "end #41 hunt after 140 ticks: hunt failed: NoPath" at 4,320 (the walk had "sprint refused, water" at 4,320).
  - And by night, Spider 981 at 6,500, 46 off: "end #66 hunt after 260 ticks: hunt failed: NoPath" at 6,760.
  - So it is not the hit rate (no blow was sent) and not a time-out: every hunt lost its path within 40 to 260 ticks, the spider 26 to 46 off. Spiders climb walls and stand where a walk does not reach; that is a hypothesis, not read from the files (the ledger gives distance, not the spider's cell).
- **Cobwebs:** none was taken as a source in any of the 4 bots. No "string source Cobweb", no "cut Cobweb", no "dig toward the Cobweb", and every kit end counts "0 cobwebs". `bow_kit_string_source` asks for exposed cobwebs within the shared search (`SEARCH_RADIUS` 24 round the bot) at every kit tick, so **no exposed cobweb came within 24 of a bot while its kit ran**. The ledgers and senses rows do not record blocks seen outside that search, so whether a mineshaft was in sight further off cannot be read from them; no rail, spawner or cave-spider line appears in any of the 4. A replay of the recordings (`replay ledger`) or a probe with `why` is what would answer that.
- **The `why --seen` guard (director):** `--seen` reads the world's own blocks, unseen ones included; it is an offline analysis tool only. A fix built on its read acts only on cells it marks "seen", never on "unseen" ones: "unseen cobwebs at d" means a mineshaft was there but not in sight, a reason to explore or look, never a target.

### The NoPath cause, from the recording (probe 46226098800, `why` with positions, race 46220686534 lane 0)
- **Every hunted spider was in a cave 23 to 40 blocks under the bot**, which stood on the surface. `why` at the hunts' ticks:
  - Spider 131, t 765 to 819: the bot at (34.9, 72.0, -71.2) on grass; the spider at (36.7, 46.1, -70.7), in an air pocket at y 46 walled by andesite with water over it at y 49 (`--blocks` round (36, 46, -71)). 26 below, 2 across.
  - Spider 589, t 2,020 to 2,039: the bot at (80.5, 63, -54.0) on stone; the spider at (92.9, 30.0, -38.4). 33 below.
  - Spider 875, t 4,170 to 4,319: the bot at (80.5, 63, -41.9); the spider at (81.5, 30.0, -39.5). 33 below, 2 across.
  - Night Spider 981, t 6,490 to 6,759: the bot at (94.5, 66, -77.7); the spider at (94.7, 40.1, -77.3). 26 straight below. A second spider at (79.6, 21.0, -67.2), 45 below.
  - All four at 16.0 health throughout.
- **Which hypothesis:** neither as stated. **H1** (the path's goal is the spider's own unstandable cell, on a wall or ledge) is not it: the hunt's goal is `Goal::Near` round the spider's feet, and each spider stood on a cave floor; the route failed because the cave is shut off from the surface the bot stood on, 23 to 40 blocks down through rock and water. **H2** (the night spider closes in and the defend takes it) is not supported: Spider 981 stayed in its cave at y 40 the whole night hunt and never came within reach; no defend fought a spider in this bot.
- **Structural cause:** the kit's spider sources are the server's entity list, which holds every mob in tracking range through rock. The kit (and `rank_string`) ranks a spider by its straight distance (26 to 46) with no test that the bot can see it or reach its level, so it picks cave spiders under the bot it can never walk to. The hunt then fails "NoPath", which also hides whether the walk had no route, ran out of time or lost the target (`HuntFailure::NoPath` covers all three).
- **Fix to make (not yet coded; for the director's go):** a spider is a string source only when the bot sees it: its cell admitted by the seen rule (`plan::seen::source` on the spider's feet cell or eye cell), the same rule the blocks obey. A cave spider seen down a shaft or a cave mouth still counts. The hunt's failure is named (no route, deadline, target lost) in its note.

### Cobwebs at any range (probe 46226255644, `why --seen cobweb,rail,powered_rail,spawner --radius 96` at each kit's end, the 9468f1ec races)
- **No cobweb and no rail anywhere within 96 blocks of any of the 4 bots, seen or unseen**, at every height of the world each bot held (typecraft lane 0 at 6,900 and lane 1 at 17,660; far-fortress lane 0 at 17,700 and lane 1 at 17,720). So no mineshaft lay within 96 of those bots' paths in either world, and `SEARCH_RADIUS` 24 hid nothing: there was nothing to hide.
- Spawners only: typecraft 1 seen (at (127, 65, -35), 54 to 78 off, first sighted at tick 200) and 1 or 2 unseen (deep, y -17 and -38); far-fortress 3 to 5 within 48 to 107, all unseen now (y -19 to 31; memory's first sightings at ticks 80 to 200).
- **Reading:** cobwebs are not a source these two worlds offer near the kit; the string has to come from spiders (seen ones, after the sight rule) or from further afield. "Unseen spawners at d" are a reason to look, never a target (the `--seen` guard above).

### Race B, read from the files (c5018a29 against main b310d7d3; 46227371946 and 46227373771 new, 46227375969 and 46227377868 main; 2 lanes x 1 bot each, cap 24,000). **Every lane started from a pre-gen-xray snapshot** (typecraft `ready-45128866973` lane 6, far-fortress `gear-46127598383` lane 2), so its memory carries X-ray sightings; the reading is of the kit's flow, not of what the bot could see.
- **Outcome:** bow 0/4 on c5018a29, 0 string in all 4 (by source: pickup 0, cobweb 0, day hunt 0, night hunt 0, other 0). Main runs no kit (0 kit notes). Stages: new ready, ready, gear, gear; main ready, **iron_kit**, gear, gear: the kit's 17,000-odd ticks of waiting cost typecraft its only iron_kit.
- **Typecraft (both lanes):** "waiting for the night" at 3,600 and about 4,100; a hut at dusk (5,600 and 5,580, "no spider in reach"); "night hunt begun, the guards met" at 6,640 and 6,800; **0 night hunts**; "the night gave no string" at dawn (17,640 and 17,600). Lane 1 made 16 arrows (flint from gravel, 5 cuts) and lane 0 6 feathers. All night the ledger names no spider: lane 1's mob lines are one creeper (#630, 12 to 28 off) and two endermen at 119 and 122.
- **far-fortress:** lane 0 began the kit under ground at 2,400 and paused; "night up refused (dark, no hut)" at 5,460 ended it at once (wall 4c fault 2, working as built). Lane 1 began under ground at 4,540, huts at 7,120, 0 night hunts, "the night gave no string" at 17,720.
- **Reading:** the night-wait fixes fire as designed (the refusal ends the kit; no dig while waiting). The string wall stands: by day no spider is in sight, and by night the bot sits shut in its hut, which also blinds it (no ray leaves a sealed hut), so under the sight rule it can never see a spider come. No spider came within the server's tracking of these bots either.

### 4d. The string fix, on the sight rule (plan, 2026-12-01; code on issue-76-bow over wip-76-sight 064f4cf0, lands when sight merges)
- **Needs:** string from spiders the bot can see, walked to by a route that ends where it can strike, and, by night, spiders brought to the bot instead of the bot shut away from them.
- **1. Seen spiders only.** Every spider source asks `plan::seen::entity_seen` after the radius: `bow_kit_spider_near` (the give-up clock and the hut's exit), `bow_kit_string_source` (`rank_string`'s spiders), `bow_kit_hunt` (chickens too). An unseen one in range is noted once by `Plan::note_unseen` ("not in sight, never a target: Spider <id>", what "a spider for string"). String or feathers lying are walked to only when seen. The volley's draw is barred on a foe not seen at its start (`Bar::Unseen`, appended).
- **2. The goal: a seen standable cell within reach.** The kit's hunts run `hunt::Approach::Sighted` (appended; the food hunt keeps `Near`): the walk's goal is the nearest cell (to the bot) that is standable (`path::Cells::standable`), seen (`seen::source` admits its floor or the cell), and whose eye is within `STRIKE_REACH` of the spider's middle (`hunt::stand_cells`); the first of `CANDIDATES` that routes is walked to. None: the hunt fails `NoStand`. The strike waits for the spider in sight.
- **3. Retarget on loss.** In a sighted hunt the spider's place is updated only while it is seen; out of sight it is chased to where it was last seen, and after `SIGHT_LOST_TICKS` unseen the hunt ends `Unseen`. The walk's failures are named, by accretion (`NoPath` kept): `ReAim` (no route when it moved), `Deadline`, `TargetLost`, `NoStand`, `Unseen`. The kit then takes the next seen spider and notes "bow kit: retarget after Spider <id>" with the failure.
- **4. By night, hold ground.** With the guards met (iron armour worn, health over the danger line, no creeper within the flee radius) the bot no longer builds a hut: it stands under the open sky, "bow kit: holding ground for spiders" (once a night), and a seen spider that comes within the kit's radius is hunted (spiders hunt a player they see within 16 blocks). A guard failed: the hut, as before. In the hut with the guards met again, it digs out ("bow kit: out of the hut to hold ground"), at most `huts` times a night.
- **Done (world terms):** a bot from spawn makes a bow from spider string with no unseen spider chosen and no death; counted as bow kits made, "holding ground" notes, spider hunts begun and how they ended (Done, NoStand, Unseen, ReAim, NoPath).
- **Risks:** holding ground draws zombies and skeletons too (the defend fights them; under danger health the hut); a creeper that walks in late (the guard sends it to the hut); a night with no spider still costs the night.
- **First paired race of 4d (50853ad0 against main ac9e57d7, 1 lane x 4 bots, cap 24,000; typecraft `ready-45128866973` lane 6, new 46834676968):** the kit began in 4 of 4 and the retarget fired (1, 2, 5, 5 times, after chicken hunts "Lost": four bots share the chickens). Three kits ended "no more walks" at 1,540 to 1,640, by day: `explore_walk` found no walk twelve times running, and each failed ask was counted as a walk (12 asks in about 240 ticks, no "nothing in sight, look" note). Fix: a walk counts only when found; a failed ask is noted "bow kit: no explore walk found" and retried 200 ticks on, so a run of them is bounded by the give-up clock, which waits for the night. Test `an_explore_walk_not_found_is_noted_and_not_spent`. Tried and dropped: twelve walks made also waiting for the night (d554aa0c). It idled the bot by day up to 10,600 ticks and broke #77's `a_bot_gathering_its_ready_logs_ends_with_the_chest_carried` (probe 46844325151: the wait began at 1,939 with 10,622 ticks to dusk); twelve walks made still end the kit "no more walks". Open for main: the night wait idles the whole run by day (race B's kits cost typecraft its iron_kit); letting the flow go on by day and taking the kit up again at dusk is the structural fix, not made here.
- The 4 single-bot races before it (46827665786, 46827669431 new; 46827672800, 46827676341 main) started from G3's `iron_kit` snapshots of race 46820720511, which hold no armour or sword: the clean flow's kit gate is false there, the bow kit never begins (0 notes), and they say nothing about the fix.
- **Main's decision (2026-12-02): string is opportunistic, the run never idles for the kit.** Waiting for the night by day the kit hands the run back ("bow kit: the run goes on by day"); a seen spider in the dark (night, or not under the open sky) within `string_reach` 16, with the night guards met, in the race before the Nether with no bow and under 3 string, is hunted during whatever task runs: the hunt always-row's string chance (`Plan::string_chance`, `Plan::string_hunt`; a fenced `>>> string` block in lib.rs), noted "bow kit: string taken off-task" or "bow kit: string off-task, no way to <kind> <id>". At dusk with the kit wanted and the bot under the sky it holds ground. The bar: no cost to iron_kit or gear against main. Tests `a_seen_spider_in_the_dark_is_taken_off_task_by_any_task`, `no_string_off_task_by_day_in_the_open_out_of_sight_out_of_reach_or_unguarded`.
- **Paired re-race of 90d2c4f8 against main ac9e57d7 (1 lane x 4 bots, cap 24,000; release publish failed with HTTP 422, read from the lane artifacts):**
  - typecraft new 46855683980: **the first bow on #76**. b00's kit hunted Spider 1335 by day (retarget after Chicken 108), the defend fought the spiders that came, it gained 4 string from the kills (5,580 to 5,780, credited to the night hunt) and crafted the bow at 5,860 with 12 arrows; the kit ended "clock out" at 12,340 short of 16 arrows. b00 then **died** at 14,700 to a night swarm of spiders (five near), in a 900-tick defend Fight begun at 13,800 while it pressed furnaces on the surface after the kit: health 20 to 0.2 with no retreat (the defend's, not the kit's, but the kit kept it on the surface into the night). b02 took string off-task once (2 string, by night) and its kit ran to the cap ("no dusk within 12542"); b01 held ground one night for nothing ("the night gave no string" at 17,540); b03's climb was refused under ground at 3,360. Stages: ready 3, iron_kit 1. Main 46855695786: iron_kit 3, ready 1 (and 4 of 4 iron_kit in 46834689207).
  - far-fortress new 46855690075: kit begun 4 of 4 under ground; 1 refused at dusk, 1 reached the Nether, 1 died to a stalagmite at 3,940 (under ground, not in a kit task), 1 at gear. Main 46855700627: nether 2, gear 2.
  - **The bar (no cost to iron_kit or gear against main) is not met:** typecraft iron_kit 1 of 4 against 3 of 4 and 4 of 4; 2 deaths in 8 against 0 in 8 (1 of the 2, the stalagmite, not the kit's). Bows 1 of 8 against 0.
- **Main's decision after that race (2026-12-02): the kit closes at "the run goes on by day"; string after it is off-task only.** When the give-up clock runs out by day the kit ends with that reason (no wait for the night by day, no hut by day, no dig held back); run out in the dark, the night hunt runs as before. Tests rewritten: `by_day_the_give_up_clock_closes_the_kit_and_the_run_goes_on`, `at_night_the_clock_begins_the_night_hunt_with_the_guards_met`, `the_night_spent_with_no_string_ends_the_kit`, `by_day_after_the_clock_a_seen_cobweb_is_left_and_the_kit_closed`; `no_dusk_within_the_wait_ends_the_kit` and `the_night_wait_holds_back_a_dig_and_notes_it` dropped (their paths no longer run). The swarm death goes to the defend's owner (#75), not #76.
- **Paired race of 07f48e8b (kit closed by day) against main 60240e1a, 1 lane x 4 bots, cap 24,000:** typecraft new 46863918471: kit begun 4 of 4, ended 3,260 to 3,640 (3 "the run goes on by day", 1 "dark, under ground"), stages ready 4; main 46863927857: ready 3, nether 1. far-fortress new 46863923002: kit begun 4 of 4 under ground, 2 off-task string hunts (both NoPath), 2 kit spider hunts, stages gear 4; main 46863932366: gear 3, nether 1. Deaths 0 and 0; bows 0 and 0. New is 0 of 8 past ready or gear, main 2 of 8. Main itself moved: on ac9e57d7 the same typecraft snapshot reached iron_kit 4 of 4 and 3 of 4, on 60240e1a 1 of 4. What the kit still costs is its first 3,300 ticks: the chickens, gravel and arrows, and the give-up clock's `string_wait` (3,000) with nothing in sight.
- **string_wait 600 (main, 2026-12-02):** the give-up clock was 3,000 of the kit's 3,300-tick cost in the last pair; with string off-task after the kit it is cut to 600. Test `no_string_source_in_sight_ends_the_kit_early` moved to 600/800.
- **Paired race of 6e90bc0a (`string_wait` 600) against main 60240e1a, 1 lane x 4 bots, cap 24,000 (publish 422 again; read from the lane artifacts):** typecraft new 46885866069: kit begun 4 of 4, all closed "the run goes on by day", 3 kit spider hunts (2 ended `Unseen`, 1 `NoProgress`), stages ready 4; main 46885876554: ready 4 (1 died in lava at 19,720). far-fortress new 46885871058: kit begun 4 of 4 under ground, 4 ended "dark, under ground" at 601 to 2,436 kit ticks, stages nether 1, gear 3; main 46885882057: nether 1, gear 3. **No cost against main** (same stages in both worlds; deaths 0 against 1). Bows 0 and 0.
- **Where #76 stands (shipped as "Part of #76"):** the kit no longer blocks the run, and string is taken off-task when a seen spider comes near in the dark. The bow itself is not reliable: 1 bow in 24 kit runs over the 4d races (46855683980 rs-l00-b00). The string wall is what the files say: by day no spider is in sight of most kits; the near ones are in caves under the bot, unseen and never chosen; the off-task and kit spider hunts that fired ended NoPath, Unseen or NoProgress; no cobweb lies within 96.

### 5. A cobweb cut with no sword drops nothing (read from the Dec 1 to 2 spawn-race ledgers, 2026-12-02)
- **Seen:** 46 bots picked a seen cobweb as their string source ("string source Cobweb") and 34 began to cut one ("cut Cobweb"). Of the 99 digs, 76 were made with no sword gained on the ledger and ended "failed: Uncollected (drop last seen at None ...)", about 760 ticks each; 5 were made with an iron sword and 5 of 5 ended "dug". The rest were cut short (defend, escape, a walk). Three bots of 46943714587 (b02, b04, b06) spent 6 cuts each, 4,260 to 4,580 ticks of digging a bot, for 0 string. (The ledger counts gains, so a sword already in a snapshot's pack is not seen; these starts are spawns.)
- **So the earlier reading was wrong in part:** "no cobweb lies within 96" held for the two snapshot worlds of 4d, not for spawn seeds. On the heads that hold the kit, 5 bots reached 3 string; 4 of them made the bow (46932777656 l01-b08: cobweb 45,140, 3 string 45,780, bow 45,820) and 1 died first.
- **Structural cause:** the kit read loot_table/blocks/cobweb.json ("1 string to anything but shears") and not the block's own rule. The cobweb needs the correct tool (generated/hardness.rs `needs_correct_tool`, true for cobweb), and only swords and shears are correct (generated/item_props.rs), so by hand it breaks in 400 ticks (4.0 x 100) and drops nothing. The rank, the dig and the give-up clock all counted such a cobweb as 1 string.
- **Fix:** a cobweb is a string source only with a tool held that harvests it and is not shears (`bow_kit::web_tool`). With none, a stone sword is made where the bot stands from what is held (`WEB_SWORD_ROW`, no trip, at most `web_sword_acts` acts), noted "bow kit: stone sword for a cobweb"; else the cobweb is left, "bow kit: cobweb at ... drops nothing with no sword" (once a cell) and "bow kit: no sword for the cobweb (why)", and the run goes on. Tests `with_no_sword_a_cobweb_is_not_cut_and_is_noted_once`, `with_stone_held_a_stone_sword_is_made_by_the_cobweb`, `shears_alone_are_no_tool_for_a_cobwebs_string`.
- **Not yet judged:** on a race.

### Wall 5, judged on races (05f0951e against main bee1cadf, 1 lane x 14 bots from spawn, cap 72,000; merged as #126)
- **cold** (46990792583 new, 46990797861 main): bows 5 against 1, 3 string 4 against 1, gear 10/14 against 7/14, deaths 8 against 8. The sword row fired in 7 of the 7 bots that saw a cobweb.
- **shore** (47002809972 new, 47002814153 main): bows 0 and 0, gear 6 and 6, deaths 7 against 5 (all after tick 13,000, none in a kit task). The spawn mineshaft at (-427, 67, 72) is met at tick 3,400 with an empty pack ("under 2 stone held") and never again: the bots spawn 470 to 730 blocks from it and the 2 that pass it do not come back (senses rows). So remembering a cobweb for later is no help there.
- **typecraft** (47013731502 new, 47013735301 main): no bot saw a cobweb in either arm by tick 26,000.
- **Reading:** cobwebs give bows only on seeds whose mineshafts lie on the bots' way. On the others the bows come from skeletons.

### 6. Skeleton bows are taken only by chance (Dec 1 to 2 spawn races and the wall 5 races)
- **Seen:** of the 19 bows gained, 9 were crafted (the kit) and 9 came right after a skeleton's death near the bot, with its bone ("item bone 0 -> 1" in the same tick): drops walked over by chance. 1 is unread.
- **Cause:** the kit's pickup (`bow_kit_pick`) wants string, feathers and flint; a dropped bow lying in sight is never walked to.
- **Tried and reverted:** while string is wanted (no bow held, under 3 string), a seen bow lying within `pick_radius` walked to like string, noted "bow kit: pick up Bow at <cell>" (98ead4ad, issue-76-bowdrop). Paired race on typecraft, 98ead4ad against main a1a0dca2 (47023631317 new, 47023635078 main, 1 lane x 14 bots, cap 72,000): **0 "pick up Bow" notes**, so no evidence; reverted (AGENTS.md 4.8). Drops are rare (9 in about 1,000 bot runs), so a 14-bot race cannot judge it. Both arms carry wall 5: new made 2 bows from cobwebs (stone sword then cut), main 0; new reached ready with 1 bot, main gear; deaths 5 against 2, none in a bow-kit task.

### 7. A bow made on the way has no arrows (the wall 5 and 6 races)
- **Seen:** 7 bots made a bow after the kit (cold 46990792583 b00, b03, b04, b09, b10; typecraft 47023631317 b10, b11). All 7 had 0 arrows to the end of the run, and 0 "volley" notes. So no arrow was shot at a skeleton or a blaze by a real bot.
- **Cause:** the arrows (feathers, flint, sticks) are made only in the kit, which runs in the clean flow's surface phase before `ready`; the bow made on the way (`bow_kit_bow_here`, the bow-room row) makes the bow alone. Most bots never reach that phase in a 72,000-tick race from spawn.
- **Next:** arrows on the way once a bow is held: arrows lying in sight (skeletons drop 0 to 2) and feathers lying (from the food hunt's chickens) picked up with the kit's pickup guards, gravel redug for flint and the arrows crafted where the bot stands, each noted and counted. Judged on cold (cobwebs on the way) by volley notes from a real bot.
