## The room for a pearl (on), with the hunt's three unmerged switches (off)

### What changes behaviour

`[pearls] room_kinds` is on: at the burrow, with every main slot full and a pearl on the ground within `collect_range` of O, the bot drops one stack of the first listed kind it holds (pointed dripstone, dripstone block, nether brick fence, ladder, furnace), one drop a 40 ticks, and writes `room for a pearl: drop K from slot S`. The junk drop (`Plan::equip`) does not run while the bot stands at the burrow, and the keep table has no row for these kinds, so a pack full of them never made room.

### Evidence

- Off, race 50597271044 lane 1 (forest snapshot): 6 endermen killed, 4 pearls dropped 0.0 to 0.6 from O, 0 picked; `no slot for a pearl` 19 times. The pack at the first kill held 153 furnaces, 35 dripstone blocks, 11 pointed dripstone, 6 nether brick fences and a ladder.
- On, race 50607462851 (same snapshot, 4 lanes of 1 bot, cap 36,000): the drop was made on 2 of 4 bots, once each (pointed dripstone); 8 pearls dropped, 8 picked. 15 kills and 8 pearls over the 4 bots, 2 pearls each.
- Unit test `the_room_for_a_pearl_drops_only_listed_main_stacks` (a pure function over the slots: list order, lowest main slot, never an unlisted kind, never a slot outside the main 36). Probe 50600841789 green on the off form.

### What comes along, off

The branch stands on the hunt's earlier unmerged work, all behind switches that stay off: `descend`, `site_level` and `look_line`. The line look-out fires and provokes (21 of 27 look-outs in races 50591810550 and 50597271044) but was flat on pearls at 8 bots against 6 (1.0 a bot both ways), so it is not turned on here.

### Unverified

- forest > pearls_6 is still 0 passes: the best bot holds 2 or 3 pearls of 6 at the cap. This PR stops pearls being lost on the ground; it does not raise the kill rate, which is the leg's wall.
- One world (the forest snapshot). The drop is rare (3 bots of 12 met a full pack with a pearl down), so the count is small.
- A dropped stack lands near the burrow and could be picked up again later; in the two firings it was not.
- Race 50607462851 ran the head before `room_at` and `room_drops` were `serde(default)`. A plan state saved without them did not load on that head (CI's cases failed "missing field room_at"), so that race's bots may have begun from a fresh plan state rather than the snapshot's. The pearls counted are real; the comparison with earlier races is weaker for it.
