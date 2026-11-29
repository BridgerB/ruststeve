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
