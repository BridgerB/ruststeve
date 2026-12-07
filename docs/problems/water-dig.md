# Water dig (#231): a dig from the water, cut by the water escape, forever

Owner: fx-stall. Signature `stone_pickaxe|no-progress|dig` (bot-failure #231).

## Needs

At the table stage the needs planner mines stone for the stone pickaxe. It takes an exposed stone near (the opportunity walk), walks to a stand beside it and digs.

## Risks

A stone whose face is under a pond's or the sea's top is dug from a stand in the water. Afloat, a dig is 25 times slower (5 for the water, 5 off the ground), so the water escape cuts it first. The escape takes the bot to dry land, often onto the same stone, and the next choice walks back into the water beside it and digs again.

## Last recorded failure

Race 47744845996 (main d07c5463): rs-l00-b12 (wreck-treasure) cut the dig of (-644, 62, -12) 433 times; rs-l05-b00 and rs-l05-b13 (far-stronghold) cut (-154, 62, -227) 116 times and (-158, 63, -223) 85 times. Each loop is 80 ticks: dig 40, escape 40. All three ended no-progress at the table stage with a wooden pickaxe.

## Done (in world terms)

A dig cut by the water escape refuses its block (as stairs cut into water refuse theirs), the ledger note `dig cut by water: refused <cell>` saying so; the next stone is another, and the bot reaches stone_pickaxe from the #231 snapshot.

## Fix

`crates/plan/src/lib.rs`, where the water escape starts: a running `Task::Dig` is refused at its target (the timed refusal, for good after `BLOCKED_AFTER`). Test `crates/plan/tests/water_dig.rs`.
