## Cases keep what the recording shows past the stop, fire included

Stacked on issue-case-latemobs (merge that one first). #218's exact case (a blaze fight at the nether spawner after the stop, the bot ending at 3.0 health idling by health) passed in the sim because the case stopped keeping the recording's mobs, blows and blocks at the recorded stop, and because the blazes' damage was fire the sim never lit.

- Mob tracks, late spawns, blows, drops and block changes are kept to the stop plus `PASS_TICKS` (the window the case runs), with the stage at the stop kept apart so only a stage above it passes.
- The damage the bot took that no mob dealt is tallied by type (`Case.world.other_hurts`, printed by `replay case`): #218's was `on_fire` 6 hits / 6.0 health and `in_fire` 0.5.
- `on_fire` and `in_fire` damage is played as the blows the recording shows, skipped while the sim bot is itself burning (`fire_ticks > 0`), so lava and fire blocks are not counted twice.
- A stall case's window gets `IDLE_SLACK` (3,000) more ticks, since the sim's stall may begin a little after the recorded one.

Evidence (probes on this branch, #218's own bot rs-l05-b01, race 48481289227 lane 5, cut 144000, recorded stop 145440 stage spawner, NoProgress idle): before, Passed at 169440 (health stays 13.4; 0 blows played); with the horizon (probe 48783698548) still passed, 1 blow; with fire blows (probe 48787508264) 8 blows, the sim bot idles at (135.7, 74, 44.5) with 4.0 health, the real one at (136.3, 74, 42.7) with 3.0; with the idle slack (probe 48792787261): Stopped "no progress for 24000 ticks" at 171340, task idle. The sim stall starts at about 147340, 1,900 ticks after the recorded stop, so this is a replay of the wall but not within 600 ticks of the stop: that gap is the next parity item. k of n: #218 yes (1 of 1 for this case); the 54 picks are not re-measured.

Part of #172.
