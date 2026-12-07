# Stall band: crown island and sand pocket (#192, #197)

Owner: fx-stall. The two signatures below, each with its cause read from the recording and its fix. The vine falls (#196) are in `climb-fall.md`.

## #192 `log|no-progress|walk-to-log`: a crown over open air

**Needs.** A bot that spawns on a tree's crown gets down to the logs, or at least stops walking at logs it has no way to.

**Last recorded failure.** Race 47695350599 (main ddd805f4), lane 3, jungle: `rs-l03-b01`, `b02` and `b04` stood on a small oak crown at about (46..48, 68..71, -62..-58) in a bamboo jungle (why probe 47768608967), 240 walks to logs each, every one "with a route", every one failing NoPath 0 to 20 ticks in, until no-progress at about 24,500 ticks.

**Cause.** The log choice (`Plan::choose` in crates/plan/src/lib.rs) took a walk when `Walk::route_now` said yes. A dig walk (`Walk::to_dig`, `Arrive::Goal`) is admitted by `route_now` with any route that has waypoints, even one whose search ran out of ground (`Status::None`): the replan probe 47774992803 shows the route to (39, 70, -45) ending after 4 waypoints on the crown, 16.5 blocks short, every cell nearer the log "no floor: air under it". The walk began, found its route stale, and failed NoPath. The log was refused 600 ticks, and the next log did the same; `canopy_down` was reached only when no log claimed a route, which was almost never. The mine and iron choices already refuse such a route (`Walk::enclosed_short`); the log choice did not.

**Fix.** The log choice refuses a route that is `enclosed_short`, with the ledger note `log walk refused: enclosed short of <log>`, and falls through to the stairs to the log, the refusal, and the canopy and explore choices after it. Test: `crown_island::on_a_crown_over_air_no_log_walk_is_begun_that_runs_out_of_ground`.

## #197 `stone_pickaxe|no-progress|idle`: a table in a sand pocket

**Needs.** A bot dug in for the night places its table in the morning and makes its pickaxe.

**Last recorded failure.** Race 47695350599, lane 1, badlands: `rs-l01-b03` dug in at (-109, 62, 56) (3 deep, a log over the head), in sand at y 62 to 64 over sandstone (why probe 47774992803). From tick 12,040 its table's place failed `NoRoom` 819 times until no-progress at 36,020; 59 relocations changed nothing, since the needs planner's next step was the same place.

**Cause.** `Place::wall` digs a wall beside the feet for room, but only one `stairs::refusal` admits, and that refuses any cell with a falling block over it (the tunnel rule against sand burying the head). In a sand pocket every wall has sand over it. A wall beside the body is never walked into, so the sand that falls in harms nothing: it only needs digging again.

**Fix.** `Place::wall` uses `stairs::refusal_unfalling` (the refusal without the falling-block rule) and digs a wall under falling blocks again as the sand falls in, up to `MAX_FALLING_DIGS` (6) counted apart from `MAX_CLEARED`. Ledger note `place: room dug under falling blocks (<n> digs)` when the place is done. Tests: `place_room.rs`.

## #195 `gear|no-progress|place`: a furnace left open

**Needs.** A place with its block in the pack puts it down.

**Last recorded failure.** Not reproduced as no-progress from its snapshot on main 2bebb32c (race 47781902570, 0/8 under cap 36,000), but `rs-l01-b00` there ran the same stall: "smelt collect dropped: stalled" at 28,840, then three places of its table, each "place stalled (no progress for 1200 ticks)", with no other ledger line, until the cap. The original cases (race 47722087854 `rs-l04-b04`) ran it to no-progress the same way after a stalled smelt collect.

**Cause.** The why probe 47794622466 (`why` now prints the window, the click in flight and the cursor) shows the furnace window open (id 36, menu 14, at (-565, -2, -424)) from 28,800 to past 33,000, no click in flight. Every hand-swap waits while a window is open (`hold::toward`), so the place's hold of its table waited every tick. Eat (issue 85 wall 19) and defend (171) each close a window left open; the place did not.

**Fix.** The place's dispatch closes a window left open (no click in flight) before stepping, noted `place: a window left open closed`. Test: `place_room::a_place_closes_a_window_left_open_before_it_holds_the_block`. The smelt collect that leaves the window open is not changed here.
