fix(plan): cast first makes no log trip with the pickaxes' wood held

Part of #535

## What changed

On cast first, with the kit whole and under 4 logs held, the clean flow no longer works the stock row's wood when the pack already makes the pickaxes of the descent: with the digs held and makeable (`hunt_wood::hunt_dig_budget`, the lava hunt's own count: every pickaxe's uses left, and 131 for each stone pickaxe the held sticks, planks, logs and stone make at a held table) at `config/goals.toml` `[survival]` `cast_wood_digs = 1310`, it writes "cast first: wood for the digs held, no log trip" once and goes on to the food gate and the descent from where the bot stands. The rule is `hunt_wood::wood_covers`. Under the mark the logs come first as before; 0 turns the rule off.

## Why

The director's item of Dec 22 11:30 AM (the portal step, kit to Nether). Counted on the from-spawn sprints 50727130086, 50796535952 and 50887023969 (252 bots, 163 with flint and steel made):

- 154 of the 163 wrote "cast first: logs before the descent": 104 with 0 of 4 logs, 27 with 1, 17 with 2, 6 with 3.
- The feet at the note were at a median y 21; 133 of 154 under y 50.
- From the note to the lava hunt's first line took a median 7,560 ticks (quartiles 3,520 and 13,520; 1.25M ticks over the 133 that got there). 21 never got there.
- They held a median 20 sticks, ten stone pickaxes' worth. The 20 entrants of the manager's `portal-bots.tsv` crafted a median 4 pickaxes between the kit and the Nether (third quartile 7).

One bot (50887023969 rs-l01-b00): flint and steel at 18,600 at y 28 with 1 log and 24 sticks; a hut and 4,800 idle ticks under rock to dawn; stairs up to a log at y 64; the fourth log at 26,320 and the descent begun again from the surface. Its 4 logs were not touched until 80,980, in the Nether: every pickaxe of its descent was made of sticks it already held.

The mark, 1310, is ten stone pickaxes' uses: the hunt's own six (`HUNT_DIGS`) and the nether kit's four at the lit portal. `docs/problems/lean-gate.md` wall 7 has the count; wall 6 named this as the next wall on Dec 13.

## Evidence

- Probe run 51141459879 on 6128e98e: clippy on plan and world, the plan tests with `crates/plan/tests/cast_first.rs` (`with_sticks_for_the_pickaxes_there_is_no_log_trip`, `the_wood_rule_is_a_mark_and_zero_is_off`), brain-check: success.
- Full CI on the head 62736ac9 (6128e98e with main merged in): run 51166131724, success.
- From spawn, six worlds (badlands, cold, jungle, three fresh), 14 bots a world, `until=nether`, cap 100,000:

PROOF

## Not verified

- NOTVERIFIED
