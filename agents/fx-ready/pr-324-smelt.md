fix: place a held furnace instead of walking to a far one (324)

What: in the gear row the smelt used the nearest remembered furnace within 64 blocks. A remembered furnace more than 24 blocks off is now left behind when a furnace is in the pack, the bot is not in water and has room round it (at least 8 of the 16 cells round feet and head open), so the needs planner places one where the bot stands. Ledger note "furnace left behind". Unit test `crates/plan/tests/furnace_far.rs`; write-up `docs/problems/ready-smelt.md`.

Why: on #324's prewall case (race-48256229448 snapshot-prewall-rs-l05-b02 lane-5, beached-wreck, exact, 8x1, cap 15,600) the smelt walked to a furnace 45 blocks off across water, the water escape cut it, and the two alternated about 60 times to the cap with a RawCopper drop and pick-up each time.

Proof, same case, 8 bots an arm:
- main 48437840973: 8/8 capped (6 in escape, 2 in smelt), 0/8 reached ready, 0 deaths.
- v1 48445616354: 7/8 drowned (the furnace was placed in a flooded 1-wide stair tunnel and sealed the exit).
- v2 48452386329 (not-wet test): 5 looping, 2 drowned (a bank beside water counted as wet).
- v3 48459586132 (feet/head in water): 1/8 ready, 4 drowned.
- v4 48465090144 (adds the room test, this head): 1/8 ready, 0 drowned, no smelt/escape loop at the cap, "furnace left behind" fired 34 times. The other bots ended at the cap in stairs, dig, explore and escape-idle; one died to a skeleton.
- CI 48469544594 green on head 64b4befe.

Unverified: one world only; ready 1/8 is a small gain; the issue's literal "no progress in smelt" stop did not reproduce on main (0/8), so this is Part of, not Closes. The remaining caps (stairs junk-drop, flooded iron site) are other walls.
