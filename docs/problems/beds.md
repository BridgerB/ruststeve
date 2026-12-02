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
- Parity rows: a bot sleeps at night on a flat field; a bot is refused with a zombie near (unit tests `tests/beds.rs` on hand-built worlds with a stand-in server; the jar's rules are in `config/bed.toml`).
- From spawn, on lanes of one bot (badlands and cold, cap 72,000), nights cost fewer ticks than on main and there are fewer night deaths.

## Wall 1: no sheep on badlands and cold
### Needs
A bed needs three wool of one colour; the only wool built is a killed sheep's.
### The record
Race 46834626744 (this branch at f394a354, badlands and cold, 4 lanes x 1 bot, from spawn; cancelled about 25 minutes in, main's call): the four ledgers name pigs (54 lines) and rabbits (148) and one fox, no sheep; "bed: hunt sheep" fired 0 times. The biome files allow sheep in wooded badlands and snowy taiga (weight 12), but none came within sight of the bots' walks, and by the first dusk all four were mining underground (lush caves at y 15), where the night's rows (the bed's and issue 78's hut) never run.
### Not met on sheepless seeds
- **Wool from string**: `white_wool` is four string (a 2x2 recipe the needs planner already has); twelve string is six to twelve spiders (0 to 2 string each), and the keep rule holds string for the bow (issue 76). Not built: a spider hunt at night is the danger the bed is for.
- **A village's beds**: every village house has beds; the nearest village is 457 blocks from badlands' spawn and 710 from cold's (config/seeds.toml). Not built: a walk of that length for a bed costs more than the nights it saves before the portal.
- **Shears**: two iron; a sheared sheep gives 1 to 3 wool and lives. Not built: iron comes after the first night.

## Judge
Per arm (this branch and main at the same base): `race.yml -f seed=typecraft,far-stronghold -f lanes=2 -f bots=1 -f start=spawn -f goal=race -f cap=72000 -f revive=true`, 8 runners in all (main's call, 2026-12-02: the seeds whose spawn biomes hold sheep; lanes of one bot, since a 14-bot lane never skips a night). Counted per arm: sleeps, nights skipped, night deaths, deaths by day, respawns at the bed and away, wool hunts, crafts and beds placed (the close note "beds: ..."), and the senses rows at night (the night's ticks).

## Wool on the junk list
The keep rule lists every wool as junk (overworld-leg wall 10). While a bed is wanted (none held or placed, the craft not given up, wool held) the drop rule's junk list loses every wool (`bed::wool_kept`), noted "bed: wool kept off the junk list" once a run.
