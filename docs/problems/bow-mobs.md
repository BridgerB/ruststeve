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
