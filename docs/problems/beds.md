# Beds: sleep through the night and set the respawn point (issue 79)

The design is in [`brain/ruststeve/design/beds.md`](../../brain/ruststeve/design/beds.md); the numbers and their sources in `config/bed.toml`.

## Needs
Night mobs are the biggest killer from spawn (race 46803479148, badlands, 14 bots: 34 night deaths against 7 by day). Issue 78 (wall 6) answers the night with a hut or a hole dug by hand. A bed skips the night where the server lets it, and sets the respawn point near the work (issue 81 needs it).

## Risks
- **The night is skipped only when enough players sleep.** `SleepStatus.sleepersNeeded` is max(1, ceil(active x `players_sleeping_percentage` / 100)), and the gamerule is 100 by default. In a 14-bot lane one sleeper never skips the night. The bot reads the server's "sleep.players_sleeping a n" and gets up to shelter, so its respawn point is set and it does not lie in the open. **Multi-bot races cannot show the skip.** The bed is judged on lanes of one bot (main's call, 2026-12-02: the real game is solo, and a gamerule change would let one bot's sleep save the others in the same lane).
- **Wool:** sheep spawn (weight 12, groups of 4) in plains, forests, taiga, snowy taiga, savanna, jungle and both badlands, but not in snowy plains, the pale garden or the stony shore (biome files, probe 46832213548). Wool comes from kills only, one per sheep, so a bed takes three kills of sheep of one colour, seen within 32.
- **The sheep's wool index** (18) is derived from the class tree: Entity 8, LivingEntity 7, Mob 1, AgeableMob 2, Animal 0. If it is wrong, no sheep reads as having wool: "bed: hunt sheep" counts 0. That count is checked in the judge.
- A bed in the Nether or the End explodes. The bed's rows run only in the overworld.

## Done (in world terms)
- Parity rows (the issue's bar, read literally): `z01-bed-sleep`, asleep at night on a flat field, and `z02-bed-zombie`, refused with a zombie near, real against the model (`sim::bed`), in `config/moments.toml`. The planner's own pieces also have unit tests (`crates/plan/tests/beds.rs`, a stand-in server).
- From spawn on the seeds of `config/seeds.toml` (all 16), nights cost fewer ticks than on the previous commit and there are fewer night deaths. The previous commit is main with the beds switched off (`config/bed.toml` `enabled = false`; night mining, issue 81, is merged and stays on in both arms).

## Wall 1: no sheep on badlands and cold
### Needs
A bed needs three wool of one colour; the only wool built is a killed sheep's.
### The record
Race 46834626744 (this branch at f394a354, badlands and cold, 4 lanes x 1 bot, from spawn; cancelled about 25 minutes in, main's call): the four ledgers name pigs (54 lines) and rabbits (148) and one fox, no sheep; "bed: hunt sheep" fired 0 times. The biome files allow sheep in wooded badlands and snowy taiga (weight 12), but none came within sight of the bots' walks, and by the first dusk all four were mining underground (lush caves at y 15), where the night's rows (the bed's and issue 78's hut) never run.
### Where the sheep are
Probe 46971908656 counted the server's sheep by distance from (0, 0) on six seeds. The nearest: typecraft 73, pale garden 160, cold 215 (8 within 256, all to the south, +z), jungle 229, shore 306, badlands 424. In main's races (badlands 28 bots x 18,000, runs 46953750286 and 46956908252; cold 14 bots x 72,000, run 46946520734 lane 1) no ledger names a sheep, and no bot's senses cell came within 154 (cold) or 300 (badlands) blocks of one. The bots never get that close: 13 of 14 cold bots were under y 50 by day time 5,659 to 9,199, and a median walk to 13,000 ticks reached about 75 blocks from the first cell. On typecraft, 9 of 14 bots in the same race saw sheep.
### The sheep look (tried and reverted)
Branch `issue-79-bed-explore` at af0c2382 added `Plan::bed_look`. Once the first stocking ended, under the open sky with no bed and no three wool, it took up to 8 explore walks of 48 blocks for a sheep, in at most 2,400 ticks, and none with less than 4,000 ticks to dusk. Every walk wrote a ledger note. Race 47030423050 ran 1 lane x 4 bots on cold and on badlands, from spawn, cap 36,000, with goal race. Race 47030470284 ran 1 lane x 1 bot on cold. Both were cancelled at about game day 1 once the look was over in every bot:
- Cold, 4 bots: 26 walks (8, 5, 7, 1), from day time 4,379. Each look ended with its reason: walks spent, no open sky (twice), 3,823 ticks to dusk. Two bots went 283 and 315 blocks from their first cell, but north (one to z -259), away from the sheep at +z. The closest any bot came to a sheep was 220 blocks. **0 sheep seen, 0 hunts.**
- Badlands, 4 bots, and cold, 1 bot: the first stocking ended at tick 12,040 to 12,060, 400 to 440 ticks before dusk, so the look never walked (0 walks in 5 bots).
- An explore walk heads for the unexplored, not for sheep, and the bot cannot know where a sheep is until it sees one (no X-ray, for entities too). A sheep 215 or more blocks off in an unknown direction is luck. The walks cost about 1,500 ticks of the day's mining and found nothing. Under AGENTS.md 4.8 the code is reverted.
### Not met on sheepless seeds
- **No sheep near**: a blind look does not find sheep that are 215 to 424 blocks off (above). On these seeds a bed waits for a sheep seen by chance, on the overland walk to the stronghold.
- **Wool from string**: `white_wool` is four string (a 2x2 recipe the needs planner already has); twelve string is six to twelve spiders (0 to 2 string each), and the keep rule holds string for the bow (issue 76). Not built: a spider hunt at night is the danger the bed is for.
- **A village's beds**: every village house has beds; the nearest village is 457 blocks from badlands' spawn and 710 from cold's (config/seeds.toml). Not built: a walk of that length for a bed costs more than the nights it saves before the portal.
- **Shears**: two iron; a sheared sheep gives 1 to 3 wool and lives. Not built: iron comes after the first night, and shears still need a sheep in sight, the very thing these seeds lack.

## Judge
From Dec 5 (issue79c, director's reorientation): per arm, main at 3aff4172 plus the switch, beds on (`race-79c-on`) against off (`race-79c-off`), `race.yml -f lanes=1 -f bots=1 -f start=spawn -f goal=race -f cap=48000 -f revive=true` on every seed of `config/seeds.toml`, in batches of four seeds a side (8 runners). Lanes of one bot: in a lane of 14 one sleeper never skips the night (`sleepersNeeded` is every player). Counted (`judge.ts` of the agent's scripts) per bot from the senses rows (every 200 ticks): the ticks lived in the dark (day time 12,523 to 23,477), the dark ticks idle (the hut, the dig-in, the bed's wait), the bot's own deaths at night and by day, and the bed notes ("bed: beds off" proves the off arm).

Before (Dec 2): per arm (this branch and main at the same base): `race.yml -f seed=typecraft,far-stronghold -f lanes=2 -f bots=1 -f start=spawn -f goal=race -f cap=72000 -f revive=true`, 8 runners in all (main's call, 2026-12-02: the seeds whose spawn biomes hold sheep; lanes of one bot, since a 14-bot lane never skips a night). Counted per arm: sleeps, nights skipped, night deaths, deaths by day, respawns at the bed and away, wool hunts, crafts and beds placed (the close note "beds: ..."), and the senses rows at night (the night's ticks).

## Wool on the junk list
The keep rule lists every wool as junk (overworld-leg wall 10). While a bed is wanted (none held or placed, the craft not given up, wool held) the drop rule's junk list loses every wool (`bed::wool_kept`), noted "bed: wool kept off the junk list" once a run.

## Wall 2: beds not made before the first dusk
### The record
On the base (3aff4172) with beds on, races 47531678868, 47536513722, 47538962293 and 47542456816 (all 16 seeds, 1 lane x 1 bot, from spawn, cap 48,000): 5 beds crafted in 16 bots, 2 before the first dusk, 1 night slept. The bed was asked only inside the wood gather and once mining; shore held five brown wool at day time 10,679 and spent its logs on the goal's gather, so dusk came with no bed. A bed put down by day at the work (issue 81) was out of reach at night 3 times out of 4 (beached-wreck: NoPath 9 short, from water).
### The fix
- `Plan::bed_food_wool`: a food hunt of a sheep picks up its wool too (noted "bed: the food hunt of sheep ... picks up its ... too").
- `Plan::bed_by_day` (director, Dec 5 10:35 AM): at every choice of the goal flow by day, three wool held crafts the bed (inside the dusk margin too), otherwise a sheep seen is hunted (noted "bed: the bed's step at the goal's choice").
- The work's bed is put down only with a second bed or three spare wool; a lone bed is carried for the night (noted "bed at the work: a lone bed carried for the night"); with wool to spare a second bed is crafted to carry ("bed: a second bed to carry, from wool held").
### Wall 3: the night's try cap gave up on the use in flight
Race 47554360671 (7da025fc, typecraft): two beds by day time 10,719, the night's bed placed on the second try and used on the third; the bot fell asleep (the `sleep_in_bed` advancement) and on the same step `bed_night` read the cap (3 tries) and gave up, and the hut's walk woke it. The cap is now read only between tries (b6e8315c, test `the_last_try_of_the_night_still_sleeps`).
### Wall 4: a stale window held the bot idle
Race 47563644720 (b6e8315c, shore): a craft failed `StaleWindow`, the window stayed open and the work bed's settle waited for free hands 24,000 ticks, through the night with the bed in hand (ending `NoProgress`). Both settles now close a window left open ("bed: a window left open closed") and end the try after `settle_ticks` + 5 x `confirm_ticks` (a1640c32).
### Wall 5: no 2x1 where the dark finds a miner
Races 47574056073 (typecraft) and 47574059023 (jungle) at a1640c32: each held a bed before the first dusk; the dark found both on a mine's stairs and the night's bed said "no free 2x1 on solid floor in reach" on both nights. `bed::carve` now digs the spot out beside the feet (the facing with fewest blocks, full floor under, no fluid beside, nothing falling over; at most 6 blocks a night), noted "bed: a spot dug out" (e130fe54).
### Night deaths, path by path
The judge prints, for every night death, the bed's lines before it. Across on3 (27a54121), on6 (b6e8315c), on7 (a1640c32) and on8 b1/b2 (e130fe54): 14 night deaths; 7 in ledgers with no bed line at all (no sheep seen, no wool); 6 after only "wool kept off the junk list" (one wool from a food hunt, 9,000 or more ticks before); 1 (on8 typecraft) 860 ticks after a food hunt of a sheep, at the surface placing a table for the gear under a spider, zombie and skeleton after a respawn at world spawn. None held or had placed a bed, and none died in a bed's hunt, craft, placing or dig. wreck-treasure's 4 (on3) respawned at world spawn (no bed set), so the respawn loop is not the bed at the work's.

## Result (Dec 5, beds on at e130fe54 against off at 3aff4172)
Every seed of `config/seeds.toml`, 1 lane x 1 bot, from spawn, cap 48,000, revive on. On: races 47583004053, 47583006516, 47590261619, 47590263904. Off: 47515637924, 47519832312, 47525597092, 47530745597 ("bed: beds off" in 16 of 16).

| arm | bots | nights | beds made by dusk 1 | nights slept (skipped) | dark ticks a night | night deaths | day deaths |
|---|---|---|---|---|---|---|---|
| off | 16 | 31 | 0 | 0 (0) | 10,716 | 0 | 6 |
| on | 16 | 31 | 4 | 5 (5) | 8,948 | 1 | 3 |

Per batch (on): typecraft, far-stronghold, far-fortress, badlands 4 bots, 0 by dusk 1, 0 slept, 10,886 a night; cold, jungle, pale-garden, shore 4, 0, 0, 10,950; near-village, near-portal, near-wreck, mountain-portal 4, 2, 3, 6,050; wreck-treasure, beached-wreck, shore-wreck, near-ruin 4, 2, 2, 8,150. A slept night cost 400 to 1,600 dark ticks (near-portal: 3 nights, 1,600 in all). The on arm's one night death is accounted above (no bed held or placed). Beds stay rare where no sheep is seen (wall 1): 9 of 16 bots have no sheep line in their ledgers before the first dusk.
