---
title: Food and hunting
description: How the bot keeps fed (plan::eat and plan::hunt, issue 12c, ports of the core of clojurecraft's eat.clj and forage.clj) - the eat and hunt always-rows, the survival numbers as data, choosing safe food from the generated food components, prey derived from the generated mob loot, strikes paced by the weapon's cooldown, the pickup, and the model's mob drops.
type: reference
tags: [plan, food, eat, hunt, survival, always-rows, loot]
aliases: [food plan, FoodPlan, food look, eat, hunt, Eat, Hunt, hungry_below, unsafe_foods, hunt_radius, starving_radius, prey, game animals, MOB_DROPS, mob_drops_of, meals, kills, survival rules]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@5b49ec3 clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/eat.rs#pub fn best_food(w: &World, rules: &SurvivalRules) -> Option<ItemKind> {"
  - "ruststeve:crates/plan/src/hunt.rs#pub fn game(kind: EntityKind, rules: &SurvivalRules) -> bool {"
  - "ruststeve:crates/plan/src/lib.rs#fn choose_prey("
  - "ruststeve:config/goals.toml#hungry_below = 14"
  - "ruststeve:crates/plan/src/lib.rs#pub fn iron_pickaxes_due("
  - "ruststeve:crates/plan/src/lib.rs#pub fn iron_pickaxes_fuelled("
  - "ruststeve:crates/plan/tests/iron_pickaxe.rs#fn the_cook_site_makes_an_iron_pickaxe_after_the_shields() {"
  - "ruststeve:crates/bot/tests/food.rs#fn hungry_with_nothing_it_hunts_a_cow_and_eats_the_beef() {"
  - "ruststeve:crates/plan/src/food.rs#pub fn spend(leg: &Leg, ex: &Exhaustion) -> f64 {"
  - "ruststeve:crates/plan/src/food.rs#pub(crate) fn opening_food("
  - "ruststeve:config/food.toml#look_dry_walks = 4"
  - "ruststeve:crates/plan/src/night.rs#pub fn hand_diggable(k: Option<BlockKind>, max: u64) -> bool {"
  - "ruststeve:config/food.toml#fights_back = [\"polar_bear\"]"
  - "ruststeve:crates/plan/src/food.rs#pub fn under_rock(w: &World, origin: [f64; 3], margin: i32) -> bool {"
  - "ruststeve:crates/plan/tests/food.rs#fn a_30_minute_leg_with_3_steak_asks_for_more() {"
  - "clojurecraft:src/clojurecraft/eat.clj#(def hungry-below 14)"
  - "clojurecraft:src/clojurecraft/forage.clj#(def hunt-radius 24)"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[escapes]]"
  - "[[planner]]"
  - "[[server-model]]"
  - "[[datagen]]"
---

# Food and hunting

Issue 12c. An hour of play spends the food bar (jumps, digging, healing), and on Normal an empty bar starves the bot down to 1 health, where any hit kills: the bot eats, and with nothing to eat it hunts.

## Key files
- `config/goals.toml`: the `eat` and `hunt` always-rows after the escapes, and `[survival]` (`hungry_below` 14, `unsafe_foods`, `hunt_radius` 24, `starving_below` 6, `starving_radius` 48, `food_reserve` 32), read into `make::SurvivalRules`.
- `crates/plan/src/eat.rs`, `crates/plan/src/hunt.rs`; `Plan::always` and `Plan::choose_prey` in `crates/plan/src/lib.rs`.
- `crates/bot/tests/food.rs`: eating bread, and a cow hunted, its beef picked up and eaten, on Normal against the model.

## How it works
- **Eat** (in force with safe food held when the food the server sent is under `hungry_below`, or to heal: health under `engage_health` with food under 18, `eat::eat_to_heal`): the most nutritious food not in `unsafe_foods` (values from the generated `food` components); hold it, `use_item`, keep the hand still; done on the server's entity event 9 or the food rising; no answer in the eating time and 3 s fails (and releases the use).
- **Hunt** (prey in view, and either hungry with nothing safe held or provisioning): prey are creatures whose generated loot holds a safe food (cows, pigs, sheep, rabbits; chickens are left, raw chicken being unsafe); within `hunt_radius`, `starving_radius` at 6 food or under. The nearest of the first three a route reaches (the churn invariant); walk to within 2, aim again when it moves 2; from 3 blocks (eye to its middle) face it, hold the hardest-hitting weapon, strike when a full charge is ready (20 / (4 + the weapon's speed) ticks, by the slowdown, plus one); after the kill pick up its food drops within 4 of where it died. A minute at most. A hunt picks up all it dropped before the meal: only a row ahead of it (an escape, `defend`) cuts it. `Hunt::extra` adds drops picked up besides the food (the bow line's feathers and string, [[end-bow]]; the junk list keeps 16 feathers and 8 string).
- **Provisioning** (issue 16a, `Plan::provisioning`): aiming at the Nether or the race, in the overworld, with the safe food held (`eat::food_points`, nutrition times count) under `food_reserve`. Animals in view are hunted then without being hungry; with a portal to enter and the reserve short the bot explores for animals before stepping in, and `Plan::clean_flow`'s stocking phases explore for them until `provision_ticks` times three has passed.
- A swim off an island is not cut by hunger or a hunt: they wait for the far shore.
- A failed eat or hunt is not chosen again for `RETRY_TICKS`; a failed hunt's animal is refused.
- **The model** drops a mob's unconditioned loot on a kill (counts rolled in their range, `spawnAtLocation`'s push and 10-tick pickup delay); a parity row's mob is summoned without.

## Evidence
- Model tests: both pass.
- **Real, locally on Normal** (the bot on `--goal hold`, a hunger effect, a stone sword, a cow with no AI summoned four blocks off): it hunted the cow and ate its beef, hunted a wild cow (3 swings) and ate again.
- The parity server runs peaceful, which keeps the food full, so eat and hunt are not parity rows; the real race is their measure.

## Limits
- Raw meat only: cooking is issue 13's furnace.
- No forage walk for animals out of view when only hungry (clojurecraft's `:forage`); only provisioning explores for them.
- Hostile mobs while hunting are 12d's.

## See also
- [[escapes]] - the always-rows ahead of these.

- **A stock of cooked meat before the Nether** (docs/problems/overworld-leg.md wall 4): with `meat_stock` set (30 pieces) the race hunts on the surface for one `provision_ticks` before it goes down, the bot resumed from a `ready` snapshot too, then cooks every raw piece (`Flow::Cook`, `cook_goal`: planks for the whole cook first, then a furnace made and placed where it stands, a batch a kind through the smelt task). A kind whose meat cooks into safe food is game, so chickens are hunted; raw chicken is never eaten. `eat::meat_pieces` counts pieces, `eat::food_points` each item's own hunger, so cooked pieces count 8.
- **The kit's iron and shields at the cook site** (overworld-leg walls 4 and 8): after the meat, `cook_goal` smelts held raw iron until `kit_ingots` (3) ingots are held, a shield made counting as its ingot, then crafts shields at the cook's table up to `kit_shields` (2) from the ingots held ("cook-shield"; planks from held logs; ledger "shields at the cook site: …"). The "cooked" note counts ingots and shields.
- **An iron pickaxe at the cook site** (issue 83, lava-portal wall 2: race 46139640077 held 8 raw iron at `ready` and dug the whole portal leg with stone pickaxes): with fewer than `kit_iron_pickaxe` (1) iron pickaxes held with `spare_uses` left, `iron_pickaxes_due` counts the pickaxes the iron held beyond `kit_ingots` (less the shields made) makes, `IRON_PICKAXE_INGOTS` (3, the recipe's) each, and `iron_pickaxes_fuelled` keeps only those the fuel held or made where the bot stands (`home::fuel_ticks_held`) burns for beyond the cook without them (their smelts and 300 for their sticks): a pickaxe never adds a fuel gather (race 46148925674: four logs covered the meat and shields, 7,400 ticks against 6,600, the pickaxe's 600 more asked for a fifth log and the cook gave up on a gather with no way; then "iron pickaxe at the cook site: skipped, fuel", once). `cook_goal_with` smelts their ingots with the kit's ("cook-iron"), crafts the shields, then the pickaxe at the cook's table ("cook-pickaxe", two sticks from held planks). Never a trip for iron: only what is held, and the cook takes only a craft, a placing, a smelt or a gather. Ledger "iron pickaxe at the cook site: <step>" with the pickaxes held, the fresh ones, the due count, ingots, raw iron and sticks. `cook_goal` (no wear known) takes the kit's pickaxe as held, the shields' cook as before; the planner calls `cook_goal_with` with `fresh_iron_pickaxes`. Tests: `crates/plan/tests/iron_pickaxe.rs`.
- **Warped and crimson wood is no fuel, its sticks are** (issue 19d): the jar's `#non_flammable_wood` holds every warped and crimson item, but not `stick`, which burns 100 ticks whatever planks made it. `cook_goal` counts sticks over `STICK_RESERVE` as fuel, and its fuel row counts only planks that burn; with nether wood held it names the planks of a held log that burns ("item:oak_planks"), else sticks ("item:stick", crafted from the warped planks). Test `warped_wood_burns_as_sticks_and_the_cook_asks_for_them` (plan home).
- **The cook's hut** (overworld-leg wall 11): before the first smelt on the surface the bot walls itself in with held cobblestone (`cover::hut_block`, `Plan::hut_step`), and hunts nothing while walled in; the fuel row holds the shields' planks as well.
- **A meal has a cap, and the dragon cuts one** (issue 20g, end-dragon walls 39 and 44): a running eat is cut, its use let go, past `dragon::MEAL_CAP_TICKS` (100: the 32 of a meal and the 60 of its answer), in any dimension, and in the End at once unless the dragon is in its holding pattern more than `MEAL_CLEAR` (40) off and no cloud is on the feet (`Plan::meal_cut`, `dragon_holds_meal`; ledger "eat cut: …"). An eat held off by a row froze for 2,360 ticks (dev race 46048455555 lane 1).
- **The food plan per leg** (issue 78, docs/problems/food.md wall 1, `crates/plan/src/food.rs`, `config/food.toml`): a leg (`[[leg]]`: ticks, a measured spend in food points a thousand ticks, health expected to be healed at `heal_per_hp` 6 exhaustion, sprint beyond the sprint budget) spends `food::spend`; the bot holds `food::held`: the bar down to `hungry_below`, the saturation, and every safe food in the pack at its hunger plus saturation. A gap ranks the covers seen by food points a tick of work (`food::covers`): animals the bot sees (`plan::seen::entity_seen`, the sight rule of [[strict-no-xray]] (issue 76): the server tracks mobs through rock, so a sealed animal is never a cover, and `Plan::note_unseen_covers` notes each one within the hunt radius once, "not in sight, never a target: <Kind> <id>; a food cover"; the walk at 4.317 blocks a second and the median hunt's 200 ticks) and ripe crops with an exposed face (`World::crop_age` at its last age; the mean ripe drop from the loot table), never a scan. The first stocking (`Plan::opening_food`, from `clean_flow`) asks it for the `opening` leg instead of `food_reserve` 48 in the pack: covered, it goes on at once ("food plan", "food plan: covered"); a gap digs ripe crops in reach or walks to them ("food: dig crop", "food: walk to crop"), walks toward an animal beyond the hunt row's radius ("food: walk toward"), else looks for food while its walks find something: `look_dry_walks` (4) walks in a row with no cover seen and no food gained end the look ("food look over"), and the old `provision_ticks * 3` clock stays the outer cap. G1 before it: 111 of 112 bots of relay 46175459562 looked to the 18,000-tick clock, the median one holding 0 food points at the end. The second stocking (`meat_stock`) is unchanged; animals in view are still hunted while provisioning. Tests: `crates/plan/tests/food.rs`.
- **Up for food** (issue 78, docs/problems/food.md wall 2: 87% of the relay's hungry senses rows were under y 55): `Plan::food_leg`, first in `decide` (no always-row in force; it stands down with a foe in range or health at the danger line). Hungry with nothing safe held and no animal in reach, in the overworld, not at dusk: under rock (`food::under_rock`: the feet `under_rock_margin` under the run's own start, a solid non-tree block seen over the head; never the unseen column) it cuts stairs up ("food: up for food"), each choice gaining height or, after `up_stall_tasks`, "food: no way up"; out from under rock, the food plan's covers, then the look ("food look over"); a trip with nothing rests one `provision_ticks`; "food: fed again" when something is held or the bar is over the line.
- **The look's walks, all counted** (issue 78, docs/problems/food.md wall 3, race 46203958484): every walk the look makes (toward an animal, to a crop, out exploring) goes through `food::Look::walk`, dry unless food was gained; the look holds one animal (`Look::target`) until it is caught, gone or no longer a cover; `dusk_near` ends it ("food look over (...; dusk)"); animals that fight back (`config/food.toml [plan] fights_back`, the polar bear) are never a cover and never `hunt::prey` (a change to the hunt row everywhere), noted once a look as "hunt: skip <kind> (fights back)".
- **Starving under the danger line** (issue 78, docs/problems/food.md wall 5, race 46214363674): `food_leg` stands down only for a foe in range, never for low health alone (a starving bot on Normal is always at or under it); it notes "food: up at danger health, no foe" when a trip starts there, and at danger health refuses any walk that drops more than `path::MAX_FALL`, passes beside lava or crosses powder snow (`food::unsafe_at_danger`, "food: no safe way at danger health"). Defend's stance under the line is a retreat with no strike.
- **At food 0, a wait, never a dig** (wall 5 row c): with nothing to eat held and the bar at 0, the rest after a dry trip or no way up, and dusk, return a wait (`Task::Idle`, "food: wait at food 0", once a wait) instead of handing the bot back to the needs planner's digs and stairs down; the always-rows still answer; a foe in range stands it down.
- **No log walk after dusk** (issue 78 wall 6, `crates/plan/src/night.rs`): `Plan::night_wood`, first in the needs planner's wood gather (`Plan::choose`), after `dusk_near` refuses the walk to a log and the explore for logs ("wood: no log walk after dusk", once a night) and shelters: a hut of held shelter blocks (`cover::hut_block`), else a shaft `[night] shaft` (3) deep dug by hand (blocks breaking by hand within `dig_max_ticks` that drop themselves, no lava beside, a floor under) with a pocket beside its foot sealed by two dug blocks set on the shaft's floor, else (ground that falls) the shaft covered with a held block that stays put or left open; else a wait ("night: no shelter"). At dawn it digs out by stairs ("night: out of the shelter"). The state rides in `food::Up::night`.
- **A bed first** (issue 79, [[beds]]): with a bed held or placed, `night.rs`'s `Phase::Bed` comes before the hut and the dig-in: the bed placed and slept in, and the night's shelter only when the bed is given up for the night (a monster near, a refusal, or the server's word that the night will not pass). By day the wood gather asks `Plan::bed_day` after the night's check (wool from a seen sheep, then the craft).
