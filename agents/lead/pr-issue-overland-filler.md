## The overland's filler restock (off)

### What ships

Nothing changes behaviour as merged: `[overland] filler_min = 0` is off, and the new keep context holds only while the restock is on.

With `filler_min` over 0, before a new leg with fewer than `filler_min` bridge blocks held, the bot digs grass and dirt by hand from the ground 1 to 3 beside its feet (open over, solid under, dry beside) up to `filler_to`: 96 digs and 12 restocks a run at most. Three rules came out of races on the copies:

- **Into the pit.** After the first dig the bot steps into the pit, so the next digs are walls on the feet's level and their drops lie in reach.
- **In reach only.** `restock_next` takes only a cell within 4 on the plane and 2 in height of the feet; none ends the restock (`overland filler restock over`). A restock interrupted by a retreat or the night's hut no longer asks for digs round where it began.
- **Its dirt is kept.** A new keep context `filler_restock` (the stronghold the aim and `filler_min` over 0), first in the order, with one row in `config/keep.toml`: dirt 160. Without it the always list's dirt row (16) dropped the dirt as it was dug.

### Evidence (race copies with `filler_min = 104`, `filler_to = 160`, 1 bot a lane)

- Why a restock: race 50583617050 lane 1 (jungle, main) began a leg with 45 blocks, laid 13 over a lake, and with 31 held under the keep of 32 had every walk refused "0 to bridge" to the cap, 1,146 blocks from the fix.
- Reach, before: race 50637112185 (mountain-portal, 3 lanes): all three runs ended on digs "failed: Refused" asked from 5.5 to 16 blocks off (32, 54 and 25 of them). After: 0 refused digs in races 50644162901, 50656613726 (mountain-portal) and 50652761986, 50658523963 (jungle), 10 bots.
- Dirt kept, before: race 50644162901 lane 1: 11 restocks, 41 digs for 17 blocks kept and 41 for 38, dirt dropped 38 times. After: race 50658523963 (jungle, 2 lanes): 0 dirt drops; 43 digs for 42 blocks, 38 for 34, 14 for 13.
- Unit tests: `the_filler_restock_ships_off_and_digs_only_safe_ground` (with the reach cases) and `the_restock_keeps_its_dirt_only_while_it_is_on`. Probe 50656621341 green over plan and results; CI on this head.

### Unverified

- No paired on/off race at 8 bots an arm, so nothing here says the restock raises arrivals at the fix; it stays off until one does. The copies carried other switches.
- The restock is slow: 3,078 ticks for 43 digs and 4,171 for 38 in race 50658523963, and that lane arrived at the fix at 69,520 of 72,000.
- 160 in the keep row is the copies' `filler_to`; main's default `filler_to` is 96. The row is a ceiling, not a target.
- `crates/results` reads `Context::ALL`; its tests pass with the new context, and nothing in it was edited.
