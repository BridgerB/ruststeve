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

### Judged (Dec 7): held back
- Main 59de0553 on the snapshot, race 47811076321: 0/8 deaths (6 cap, 2 no-progress); 2 bots sat in the hurt-only state 96 and 66 senses rows (5.9 and 5.2 health, through a whole day), boxed in under rock, and lived to the cap.
- Replan probe 47826703730 (those two recordings at tick 25,000, day): the fix's planner leaves for food in both; main's makes no food choice.
- Fix f7a83c8f, race 47814214442: 0/8 deaths, the state never arose. Race 47823925652: 3/8 deaths (skeleton 1, zombie 2). The skeleton death is the one bot whose trip fired (rs-l00-b01, twice: 23,260 and 30,440): at 6.1 health the look walked toward a rabbit 91 to 113 blocks off, made no progress, walked on with a shooter in range, and a creeper retreat at 31,480 ended in two arrows.
- Pooled: fix 3/16 deaths against main 0/8. The trip turns a stall (cap at 5 health) into a walk at the danger line through mobs: no gain, so not shipped.
- Next lead: a hurt-only trip that only takes food in reach (an animal within `hunt_radius`, a crop seen), never a long look; or the look at danger health stands down while a shooter is in range (`cover::unsafe_to_work`). Needs its own pair.

### The narrower trip (Dec 7)
A trip for the health alone (`hurt_only` in `food_leg`) takes only food in reach: a hunt cover within `starving_radius` (48) or crops seen, never `explore_walk`; and it makes no walk while a shooter sees the bot (`cover::unsafe_to_work`), noted once a hold ("food: hurt, held (shooter)"). Test `a_trip_for_the_health_takes_only_food_in_reach`. A hungry trip is unchanged.
- Narrow trip ea384c65, race 47846066873: 1/8 deaths (a skeleton arrow, rs-l00-b00, no firing). The one hurt-only bot (rs-l01-b01, 85 rows at 4.9 health) fired twice, was held by a spawner within 18 ("food: hurt, held"), found no food in reach in four looks, and ended no-progress idle at 4.9. Safe, but no food is in reach on this badlands world, so no gain: not shipped.
- What would move it: food never running out before the mining leg (a reserve kept from the surface: `food_reserve`, `provisioning`), not a trip once hurt. The food plan's owner's, not combat's.
