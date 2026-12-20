## An overland leg's walk may read seagrass and kelp as water (off)

### What ships

Nothing changes behaviour as merged: `[overland] wet_plants = false`.

With it on, an overland leg's far walk classes seagrass, tall seagrass, kelp and kelp plant as the water they stand in (`path::Cells::wet_plants`, asked for through `Walk.more.wet_plants`). These blocks have no collision, so the route search classed them clear: a seagrass cell on a river's floor read as dry ground to stand on, and a walk could end in it. Every other walk in the bot is unchanged.

### Evidence

- Off, race 50630698473 lane 1 (jungle overworld snapshot): the bot stood in a seagrass cell at (-249, 62, -233) from tick 22,040 to its end at 40,820; 709 leg walks refused in 0 to 6 expansions and 316 tunnels refused by the water beside. Probe 50638996941 at tick 30,000: water, seagrass or tall seagrass in every cell within 5 at y 62, over dirt and sand.
- On, race 50641114749 (same snapshot, 3 lanes of 1 bot, copy 897b5607): 3 of 3 reached the eye fix (43,320 to 49,020), no senses row "in seagrass" and no refused leg walk from a pocket. Before it the jungle copies had 6 arrivals in 19 bots.
- Unit test `seagrass_is_water_to_a_walk_that_asks` on a hand-built world (off: clear and standable, as before; on: water, never a dry cell). Probe 50639831597 green; CI on this head.

### Unverified

- Three bots are not an arm, and the copy that ran them carried other switches (the roof walks, the pocket rule, the bridge and filler numbers), so the 3 of 3 is not this switch's alone. No paired on/off race at 8 bots an arm has been run; it stays off until one is.
- Only the overland leg's walk asks. The eye throw's walk to open ground, which first sent that bot into seagrass, does not.
- A bot that already stands in a seagrass cell when the leg begins starts from a water cell; no race has shown that case with the switch on.
- One world (jungle).
