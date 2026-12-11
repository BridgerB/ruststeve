## fix: routes keep clear of creepers; the cave walk shuns what the overworld walk does (Part of #175)

Case: the #175 prewall, exact, 8 lanes x 1 bot on main: 7/8 die (arrow 3, creeper 3, witch 1), gear 8/8. Creeper deaths came on routes that passed within a few blocks of a creeper, both in caves (the walk had no shun set below y 50 under cover) and in the open (`shun_radius` had no entry for creepers).

Change:
- `path::SHUN_CREEPER = 8.0`; `shun_radius(Creeper)` returns it, so routes avoid cells within 8 blocks of a creeper (cells within `SHUN_FREE` of the start stay free, so a bot beside one can still leave).
- `walk::deep(w)`: below `DEEP_Y = 50` and not under open sky the walk builds its cells with the shun set (`Cells::far_keeping(w, i64::MAX)`, no bridging) and `foe_ahead` applies; `more.shun` still does so anywhere.
- Ledger note "a mob to keep clear of is near the way ahead", counted.

Gate (director): an empty shun set gives identical routes. Test `an_empty_shun_set_changes_no_route` (crates/bot/tests/shun_creeper.rs) compares `plan()` with `plan_over(Cells::far_keeping)` with only a distant creeper: same waypoints and cost. `a_route_keeps_clear_of_a_creeper` checks the radius and that waypoints beyond `SHUN_FREE` stay clear.

### Evidence (paired, same exact case, 8 bots each)

- before, main: 7/8 deaths (arrow 3, creeper 3, witch 1), gear 8/8.
- after, this branch: 6/8 deaths (arrow 4, zombie 1, drown 1), creeper deaths 0/8, gear 8/8; the note fired 20 times.
- Unrelated case (the #237 badlands table snapshot, 4 lanes x 2 batches each side, no creeper shown in the notes): main stone_pickaxe 6/8, gear 3/8 (races 48591633626, 48665907124); branch stone_pickaxe 5/8, gear 3/8 (races 48655216042, 48675332275). Passing stages do not drop beyond the spread; the first branch batch had 0 firings of the new note; I did not count firings in the second. A main control showed the same spread between batches. This is noise, not a regression.
- CI: run 48679597056, green, on head 8e300125 (the race ref race-175-shun is a643cb2e, runtime identical).

### Not shown (so Part of, not Closes)

- Total deaths 7/8 to 6/8 is not a clear cut; arrow deaths are unchanged or up (3 to 4). Only creeper deaths (3/8 to 0/8) are clearly removed.
- One world, one case; the badlands pair is a noise check, not an improvement.
