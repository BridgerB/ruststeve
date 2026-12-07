# Water dig (#231, #223): a dig or a walk into the water, cut by the water escape, forever

Owner: fx-stall. Signatures `stone_pickaxe|no-progress|dig` (bot-failure #231) and `gear|no-progress|walk-to-log` (#223).

## Needs

At the table stage the needs planner mines stone for the stone pickaxe. It takes an exposed stone near (the opportunity walk), walks to a stand beside it and digs.

## Risks

A stone whose face is under a pond's or the sea's top is dug from a stand in the water. Afloat, a dig is 25 times slower (5 for the water, 5 off the ground), so the water escape cuts it first. The escape takes the bot to dry land, often onto the same stone, and the next choice walks back into the water beside it and digs again.

## Last recorded failure

Race 47744845996 (main d07c5463): rs-l00-b12 (wreck-treasure) cut the dig of (-644, 62, -12) 433 times; rs-l05-b00 and rs-l05-b13 (far-stronghold) cut (-154, 62, -227) 116 times and (-158, 63, -223) 85 times. Each loop is 80 ticks: dig 40, escape 40. All three ended no-progress at the table stage with a wooden pickaxe.

#223, the same loop one step earlier: race 47744845996's rs-l01-b02 (beached-wreck) swam toward the coal at (-100, 63, -19) 169 times, each walk-to-log cut by the water escape after 100 ticks and landed back at (-98, 63, -14); race 47668462141's rs-l00-b06 had 250 walk-to-log cuts and race 47722087854's rs-l01-b02 (shore) 80 dig cuts.

## Done (in world terms)

A dig cut by the water escape refuses its block (as stairs cut into water refuse theirs), the ledger note `dig cut by water: refused <cell>` saying so, and a walk to a block cut the same way refuses the block (`walk to a block cut by water: refused <cell>`); the next stone is another, and the bot reaches stone_pickaxe from the #231 snapshot.

## Fix

`crates/plan/src/lib.rs`, where the water escape starts: a running `Task::Dig` or `Task::ToLog` walk is refused at its target (the timed refusal, for good after `BLOCKED_AFTER`). Test `crates/plan/tests/water_dig.rs`.
