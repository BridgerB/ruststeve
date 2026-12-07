# Hurt with no healing (issue #175, band:combat)

Owner: fx-combat. Signature: `ready|death|death.attack.arrow skeleton`, 12 bots in 5 races (issue #175 body, Dec 7), the task at the end defend 8 times.

## Wall 1: hurt at food 14 to 17 with nothing to eat, never healed

### Needs
The issue's primary case and its snapshot, race 47778094173 `rs-l03-b04` (badlands, lane 3, commit 2bebb32c): the bot ate its last rabbit at tick 17,920 (food 19), a skeleton fight took it to 2.9 health at 18,040, natural regeneration brought it to 4.9 while the bar fell to 16, and there it stayed: 4.9 health from tick 19,000 to 35,000 (senses, every 1,000 ticks), food 16 then 15, nothing edible held, mining and smelting iron under rock (y 26 to -8). The case's onsets: "low health: from tick 17800, 20240 ticks in all". A second skeleton took it to 3.3 and two arrows at 37,980 and 38,040 killed it in the open of a lush cave. Vanilla regenerates only at food 18 or over (`FoodData.tick`; `eat::HEALS_FROM`), and the bot answers food only under `hungry_below` (14): neither the hunt row nor `food_leg` was in force, so the health could never come back.

The other two cases are the starving shape the food leg already answers (and failed): 47744845996 `rs-l00-b10` (food 8, 37.8% of rows hungry) and `rs-l03-b12` (food 5, 0 food points gained in 105,720 ticks, 60.9% hungry). Not this wall.

### Risks
- A trip up for food at a hurt bot's health is a walk at the danger line: `food_leg` keeps its wall 5 rules (no fall of four, no lava edge, no powder snow) and stands down for a foe in range.
- Bots on a seed with no food in reach spend a trip each `provision_ticks`, as hungry bots already do.

### Done (world terms)
On the issue's snapshot (`race-47778094173/snapshot-gear-47778094173-race-47778094173-lane-3.tar.zst`, badlands), 8 bots an arm, skeleton deaths fall against main on the same snapshot, and a bot hurt under the danger line with no food goes for food instead of mining on.

### The fix
`eat::unhealed` (health at or under `danger_health`, food under `HEALS_FROM`) counts as hunger in `eat::needs_food`, which the hunt row and `food_leg` now read. Ledger: "hunt: hurt, no healing" when a hunt begins for the health alone, "food: hurt, no healing" when a trip up or look does. Tests: `crates/plan/tests/food.rs` `hurt_with_no_healing_under_rock_goes_up_for_food`, `not_hungry_and_healing_stays_down`.

### Last recorded failure
Race 47778094173 `rs-l03-b04`, tick 38,040, 1.7 health, food 15, killed by a skeleton's arrow during defend's retreat to cover.
