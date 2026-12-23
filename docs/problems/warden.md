# The warden (issue #201, band:combat)

Owner: fx-combat. Signature `ready|death|death.attack.sonic_boom warden`, 6 bots in 3 races (pale-garden 5, near-portal 1), the task at the end defend 4, stairs 2.

## Wall 1: a warden called, and the bot digs on

### Needs
The issue's primary case and snapshot, race 47778094173 `rs-l06-b04` (pale-garden, lane 6, commit 2bebb32c): digging its own stairs down toward the lava sea (y -20 to -54, "no site, stairs in rock"), it heard sculk sensors clicking from tick 50,880, set off a shrieker 7 blocks off at 55,380 (level event `particles_sculk_shriek`) and heard `entity.warden.nearby_close` at 10 by 55,460. It went on with ten "stairs: tunnel" tasks, heard `nearby_closer` at 12 by 58,980 and two more shrieks, and a sonic boom killed it at 60,380 (7.2 health, food 20). The iron search's deep-dark margin answers sculk seen, but this was the lava hunt's stairs, and nothing answered a sound.

### Risks
- The stairs up dig, and digging is a vibration: the warden may still follow. Up is still away from the deep dark, which lies at y -52 and below in vanilla's generation.
- After the alarm runs out (`ALARM_TICKS`), the lava hunt may take the bot back down the same way. A warden with nothing detected digs back down after 60 s.

### Done (world terms)
On the issue's snapshot (`race-47778094173/snapshot-gear-47778094173-race-47778094173-lane-6.tar.zst`, pale-garden), 8 bots an arm, warden deaths fall against main on the same snapshot, and each bot that hears a warden leaves, counted in the ledger.

### The fix
`warden::alarm`: the newest warden sound (`entity.warden.*`, `block.sculk_shrieker.*`; not a sculk sensor's click alone, which only wakes a shrieker) or shriek level event heard within `ALARM_RANGE` (32) in the last `ALARM_TICKS` (1,200). `Plan::warden_leave`, first in `decide`: under rock in the overworld with an alarm, the stairs up toward the open sky (`stairs_to_surface_for`, reason "a warden called: up and out of the deep dark"); notes "warden: leave the deep dark" once an alarm, "warden: no way up" when the stairs have no way. A sound's place is what a player hears, not X-ray. Tests `crates/plan/tests/warden_leave.rs`.

### Last recorded failure
Race 47778094173 `rs-l06-b04`, tick 60,380, sonic boom during "stairs: tunnel".

### Evidence so far
- Replan probe 47862473311 on rs-l06-b04's recording: at 55,540 the fix's planner notes "warden: leave the deep dark (entity.warden.nearby_close heard at 10 (50 ticks ago))" and starts the stairs up; main's explores on. At 58,720 neither fires on 7ab5f52a (the warden's last sound was 3,230 ticks old; only sensors clicked), so sensor clicks were added to the alarm.
- Race 47869359016 (479a6fbb, sensor clicks in the alarm) on #201's snapshot: 125 leaves in 7 of 8 bots, every one on a sensor's click; no warden or shriek heard in any bot. Two bots spent the cap on the climbs; deaths 2 creeper, 1 skeleton, none during a climb (main 47866176726: 3 skeleton, 0 warden, no warden heard). Sensors were taken out again: a sensor only wakes a shrieker. With warden and shriek sounds alone, nothing fires on this snapshot, so the bots there run as main's do.

## Wall 2: the bot leaves on the shriek, and comes back

### The count
Eight from-spawn arms on six worlds (672 bots; races 51187710987, 51314109941, 51204588125, 51278289723, 51269463081, 51293060261, 51319114381, 51333041317): 6 deaths by a sonic boom. 55 bots heard a sculk sensor click, 15 a shriek, 13 a warden's sound, and 17 wrote "warden: leave the deep dark". The six that died had all left: they lived 1,100 to 11,400 ticks after their first leave note and wrote it 2 to 10 times. In four of the six a sensor's click came 280 to 20,160 ticks before the first shriek. The whole table (2,922 bots): 21 warden deaths, all holding the kit, in 1,313 bot-hours.

### The cause
Wall 1's leave lasts as long as its alarm (1,200 ticks). The bot climbs, the alarm ends, and the next choice (the diamond stairs, the iron search) goes back down into the same deep dark, where a shrieker is one warning nearer a warden each time. The iron search's own margin (16 round sculk its looks saw) is the search's alone; the stairs down and every other task do not ask it. The place is not remembered by the plan.

### Needs
Sculk seen with an open face marks a place for the run. Near a kept place, at its level, the bot leaves before anything else: up, then away, and it does not come back down there.

### The fix
`warden::sculk_leave(places, feet)`, a pure choice: the nearest kept place within `SCULK_AWAY` (48) on the plane decides; feet under `SCULK_RISE` (24) over it take the stairs up (`stairs_to_surface_for`, reason "sculk seen: up out of the deep dark's level"); feet in the `SCULK_BAND` (12) over that take a level tunnel on the heading away from it; past the distance or over the band, nothing. `Plan::sculk_step` (from `warden_leave` when no alarm is heard, first in `decide`): under y 0, a look every 100 ticks (`exposed_near`, the one sight rule) keeps a place for sculk not within 48 of one kept (16 kept), noted "sculk seen at … : leaving the level"; each leave is noted once a place and way, "deep dark refused: stairs up from …" and "deep dark refused: a level tunnel away from …". Tests `crates/plan/tests/sculk_leave.rs`.

### Risks
- Diamonds are under y 0 too: a bot whose only diamond level is a deep dark spends ticks on the climb and the tunnel before it digs down again 48 away. The kit count and its tick are read beside the warden rate.
- The place is one cell of a patch that can be wider than 48: the next look keeps the next place, and the leave runs again.

### Done (world terms)
Two from-spawn arms a side on the six worlds: warden deaths a bot-hour holding the kit against the table's 21 in 1,313, and, of the bots that wrote "sculk seen at", how many heard a shriek after it.
