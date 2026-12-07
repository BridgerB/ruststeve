# Retreat unmoved (#206): a retreat that never moves and is never "held back"

Owner: fx-stall. Signature `gear|no-progress|defend` (bot-failure #206).

## Needs

A fight that lands nothing turns to Retreat (defend.rs, `FIGHT_TICKS`, `NO_HIT_TICKS`, a swarm). The retreat walks away, straight or by a route, until the foe is past the defend's reach.

## Risks

Wall L6 (strafe, `retreat_stall_ticks`) ends a retreat that gains nothing, but only on ticks it is "held back" (a drop ahead of the way away). A retreat whose straight and routed legs run into stone is never held back, never moves, and its "retreat path" notes reset the planner's watchdog (the watchdog's mark counts events), so nothing ends it.

## Last recorded failure

Race 47744845996 (main d07c5463) rs-l05-b05 (far-stronghold): defend in Retreat from about six zombies at 4 to 5, at y 3, health 20, for 22,280 ticks; 110 of 111 senses rows at one cell (37.4, 3.0, -117.3). Race 47861298367 (main 25f594df) rs-l01-b00 (beached-wreck): defend from Spider 1165 at 4.0 for 23,960 ticks, 115 of about 120 senses rows at (4.5, 15.0, 55.7), no hit taken.

## Done (in world terms)

A retreat from a fought kind with no gain on the foe's distance, no step of the feet and no blow either way for twice `retreat_stall_ticks` (1,200 ticks) ends, noted `retreat given up: unmoved …`; the planner then leaves a foe never struck and never hurting the bot alone `FAILURE_MEMORY_TICKS`, as for wall L6.

## Fix

`crates/plan/src/defend.rs`: `Defend::unmoved`, a second `StallMark` read on every retreat tick (after the footwork's dig-in), `StallMark::moved_on` shared with wall L6. Test `retreat_stall.rs` `an_unmoved_retreat_that_is_never_held_back_ends_with_its_note` (a bot shut in a 1x1 box, the spider outside at 4).
