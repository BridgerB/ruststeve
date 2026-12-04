---
title: Potions
description: How ruststeve makes water bottles in the overworld, brews them awkward and fire resistant at a brewing stand it places in the Nether, and drinks fire resistance when lava or fire is on it (issue 85); every number from the 26.1.2 jar.
type: reference
tags: [potions, brewing, plan, window, inventory]
aliases: [brew, Brew, Drink, drink_why, brewing stand, BrewingStandMenu, water bottle, awkward potion, fire resistance, bottle detour, Slot::Potion]
status: draft
lastUpdated: 2026-12-03
verifiedAgainst: ruststeve@4afa88f
sourceRefs:
  - "ruststeve:crates/plan/src/brew.rs#pub struct Brew {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn by_water(w: &World, (x, y, z): Cell) -> bool {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn lava_near(w: &World, feet: Cell, n: i32) -> Option<Cell> {"
  - "ruststeve:crates/plan/src/brew.rs#fn brew_leg(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/brew.rs#fn bottles_leg(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/scoop.rs#pub fn bottle(target: Cell, tick: u64) -> Self {"
  - "ruststeve:crates/plan/src/hold.rs#pub fn toward_potion(w: &World, potion: u32) -> Hold {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[entities-and-inventory]]"
  - "[[wire-slots]]"
  - "[[smelting]]"
  - "[[buckets-and-fluids]]"
---

# Potions

Issue 85, problem file [`docs/problems/potions.md`](../../../docs/problems/potions.md). The rules are `config/brewing.toml`, each value read from the 26.1.2 server jar (javap and its data files, probe 46885827994).

## What a potion is on the wire
A water bottle, an awkward potion and a fire resistance potion are one item, `potion`; only the `potion_contents` component tells them apart. [[wire-slots]] keeps the potion it names (`Slot::Potion`), and [[entities-and-inventory]] keeps it per inventory slot, per window slot and on the cursor.

## The jar's facts
- `PotionBrewing.addVanillaMixes`: water + nether wart = awkward; awkward + magma cream = fire resistance; awkward + glistering melon slice = healing; awkward + phantom membrane = slow falling.
- `BrewingStandBlockEntity`: a brew takes 400 ticks; one item of `#brewing_fuel` (blaze powder) is 20 brews; the window's property 0 is the brew time and property 1 the fuel uses.
- `BrewingStandMenu`: slots 0 to 2 hold the potions, 3 the ingredient, 4 the fuel, then the inventory's 36.
- `Consumables.DEFAULT_DRINK`: a potion is drunk in 1.6 s (32 ticks). `Potions`: fire resistance lasts 3,600 ticks, 9,600 for the long one.
- Recipes: a blaze rod makes 2 blaze powder; a stand is a rod over three stone crafting materials (a table recipe); three glass make three bottles (a table recipe); sand smelts to glass in 200 ticks.
- The fortress's `spawn_overrides` include `magma_cube` (weight 3 of 28); a magma cube of size 2 or more drops `uniform(-2, 1)` magma cream, so about one kill in four gives one.

## The legs
- **The bottles** (`bottles_leg` and `bottles_next`, see [[smelting]] and [[buckets-and-fluids]], overworld, the race aim, a pickaxe held, before the Nether): four independent steps, each taken only where it is cheap (issue 85b; one detour asking for sand, water and a remembered furnace at once began 15 times and filled none, `docs/problems/potions.md` wall 3). Sand seen within `sand_reach` with a walk to it is dug (a drop lying near is picked up), but never sand with water on a side or over it (`by_water`, gen-g4's wall 14 in `docs/problems/fortress-search.md`: dug at the shore, each cell floods and widens a pit the bot ends up swimming in; race 47237006650 ended 6 of 24 bots trapped so; note "sand by water left"); it is smelted at a furnace at hand, or one held and put down; glass is crafted at a table at hand or held; each bottle is filled by `Scoop::bottle` at water within `fill_reach`. What was put down is taken along. The ticks its own tasks take are capped at `detour_cap_ticks`, its tasks at `DETOUR_TASKS`, its smelts at `BOTTLE_SMELTS`; a step not cheap here is looked at again after `look_ticks`. Each step, and the end, writes a note.
- **More rods**: while water or awkward potions are held, the spawner holds out for `RODS_WANTED + extra_rods` rods (`rods_wanted`): one rod makes the stand, the other makes the fuel, and each spent so is no longer held out for. Before the rods are all held, magma cream lying near and wart seen within `sand_reach` are taken on safe ground (`brew_gather`), and with everything the brews need held (`brew_ready`) the brewing begins at once, so the blazes are fought under fire resistance.
- **The brewing** (`brew_leg`, the Nether, after the leave walk or when `brew_ready`) runs on safe ground only (`cover::unsafe_to_work`). It digs nether wart seen within `wart_reach` (`mine`, so strict no X-ray), then crafts a stand at a table it places and places the stand, which memory watches. It crafts blaze powder, brews the water awkward, then brews the awkward fire resistant if magma cream is held. The leg is capped at `LEG_CAP_TICKS` and `LEG_TASKS`. At the end it carries the table along again and writes "brewing over: why" with the counts.
- **The brew** (`Brew`) uses the shape of a smelt and believes only the window. It puts in one powder unless the stand is already fuelled, then the `from` potions one at a time (a potion stacks to one), then one ingredient. It waits for the brew time and its slack, then shift-clicks each result out.
- **The drink** (`drink_step`, ahead of every always-row) drinks fire resistance, when the effect is not on, before the lava reaches the body. The triggers, in order: alight out of lava; in lava (the last resort); lava at the door; seen lava within `lava_near` of the feet (`lava_near`, exposed faces only); a blaze spawner on record within `spawner_near`; a task named in `lava_work` (a cast). A drink begun in lava cost 15.5 -> 6.6 health in development race 46896620420 (main, 2026-12-02: drink earlier). It drinks healing at the danger line. It holds the potion by what the potion names (`hold::toward_potion`) and is done when the effect shows or the use finishes. Its notes are "drink <potion>" with the reason, then "drank <potion>".
- **Proven on a real server**, with development starts only: `dev-brew` (race 46891802635) brewed 3 awkward potions, then 3 fire resistance, at a stand it crafted and placed. `dev-drink` (race 46896620420) drank in lava, the effect came on, and no lava hit landed after it.

## Not reached
- **Healing** needs a glistering melon slice: a melon slice from a jungle or a village farm, and gold nuggets. No stage passes a melon.
- **Slow falling** needs phantom membrane: phantoms come only to a player who has not slept for three nights, and they fly. The bot hunts neither.
- **Regeneration** brews from a ghast tear (also in the jar's mixes). A ghast is not hunted.
