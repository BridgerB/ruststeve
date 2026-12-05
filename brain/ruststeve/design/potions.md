---
title: Potions
description: How ruststeve makes water bottles in the overworld, brews them awkward and fire resistant at a brewing stand it places in the Nether, and drinks fire resistance when lava or fire is on it (issue 85); every number from the 26.1.2 jar.
type: reference
tags: [potions, brewing, plan, window, inventory]
aliases: [brew, Brew, Drink, drink_why, brewing stand, BrewingStandMenu, water bottle, awkward potion, fire resistance, bottle detour, Slot::Potion]
status: draft
lastUpdated: 2026-12-04
verifiedAgainst: ruststeve@ceaeeec7
sourceRefs:
  - "ruststeve:crates/plan/src/brew.rs#pub struct Brew {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn by_water(w: &World, (x, y, z): Cell) -> bool {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn lava_near(w: &World, feet: Cell, n: i32) -> Option<Cell> {"
  - "ruststeve:crates/plan/src/brew.rs#fn brew_leg(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/brew.rs#fn bottles_leg(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn pour_hole(w: &World) -> Option<Cell> {"
  - "ruststeve:crates/plan/src/brew.rs#fn wart_dig_held(&mut self, w: &World, tick: u64) -> Option<Option<Task>> {"
  - "ruststeve:crates/plan/src/brew.rs#fn cream_hunt(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/brew.rs#pub fn cream_cubes(w: &World, reach: f64, refused: &[i32]) -> Vec<(f64, i32, i32)> {"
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
- **The bottles** (`bottles_leg` and `bottles_next`, see [[smelting]] and [[buckets-and-fluids]], overworld, the race aim, a pickaxe held, before the Nether): four independent steps, each taken only where it is cheap (issue 85b; one detour asking for sand, water and a remembered furnace at once began 15 times and filled none, `docs/problems/potions.md` wall 3). Sand seen within `sand_reach` with a walk to it is dug (a drop lying near is picked up), but never sand with water on a side or over it (`by_water`, gen-g4's wall 14 in `docs/problems/fortress-search.md`: dug at the shore, each cell floods and widens a pit the bot ends up swimming in; race 47237006650 ended 6 of 24 bots trapped so; note "sand by water left"); it is smelted at a furnace at hand, or one held and put down; glass is crafted at a table at hand or held; each bottle is filled by `Scoop::bottle` at water within `fill_reach`, passing sources a fill failed at a while (issue 85c: one bot tried one source with no way to it nine times; noted "bottle fill: refused sources passed"). With a water bucket held the bottles need no water seen (`pour_step`, issue 85c): a hole is dug beside the feet one under the floor (`pour_hole`: a full block with a full block under it, air over it, no fluid on a side), the bucket poured into it (`Place::into_cell`; a bucket's place is a use along the look at the hole's floor, `Place::bucket_look`, since a bucket has no use on a block), the bottles filled there, and `pour_back`, asked before anything else in the leg, scoops it up again (the portal's cast needs the bucket). Notes "bottle water: ..."; at most `MAX_POURS` holes. What was put down is taken along. The ticks its own tasks take are capped at `detour_cap_ticks`, its tasks at `DETOUR_TASKS`, its smelts at `BOTTLE_SMELTS`; a step not cheap here is looked at again after `look_ticks`. Each step, and the end, writes a note.
- **More rods**: while water or awkward potions are held, the spawner holds out for `RODS_WANTED + extra_rods` rods (`rods_wanted`): one rod makes the stand, the other makes the fuel, and each spent so is no longer held out for. Before the rods are all held, magma cream lying near and wart seen within `sand_reach` are taken on safe ground (`brew_gather`), and with everything the brews need held (`brew_ready`) the brewing begins at once, so the blazes are fought under fire resistance.
- **The cream** (`cream_hunt`, issue 85c): no leg killed a magma cube on purpose, so no bot held cream (race 47246527650: 28 cubes in sight of 16 Nether bots, none). While water or awkward potions are held and no cream, a cube of size `CREAM_SIZE` (2) or more in sight (`cream_cubes`, `seen::entity_id_seen`) within `cream_reach` with a route is hunted: the hunt row walks to it with `extra = [magma cream]`, the defend row fights it, the cream is picked up. Only at or over `engage_health`, never at a lava edge (`home::near_lava_edge`: a split knocks the bot in), at most `cream_hunts` times. Asked before the rods (`brew_gather`) and in the brewing before the last mix; noted "hunt magma cube <id> for cream".
- **The switch**: `off = true` in `config/brewing.toml` turns every potion task, drink and extra rod off (the paired races' control arm; noted "potions off" once).
- **The brewing** (`brew_leg`, the Nether, after the leave walk or when `brew_ready`). Its wart comes first (`wart_walk`): nether wart seen within `wart_reach` is dug (`mine`, so strict no X-ray), else the fortress is walked for a garden (`wart_search`: a seen brick floor within `wart_search_reach`, far from every cell walked, its waypoints included; an open walk, else a far walk laying bridge cells within the fortress search's `far_bridges`; floors seen and none walked to, the one with the shortest tunnel (at most `WART_TUNNEL_STEPS`) is tunnelled to with `tunnel_toward`, up to `WART_TUNNELS`, since a far walk has no dig move and wings cut by rock cost it its whole node budget, docs/problems/fortress-search.md wall 19; a tunnel under way holds the leg's cap off). Before a tunnel, with no pickaxe worth `WART_PICK_USES` and three blackstone or cobblestone held, a stone pickaxe is made by hand (`wart_pickaxe`: planks from a log held or one seen within `WART_PICK_WOOD_REACH`, sticks, a table placed and dug back; notes "wart pickaxe: ..."; docs/problems/potions.md wall 9). These walks go on over unsafe ground, since they lead off it (noted "brewing walks off unsafe ground for wart"). A tunnel does not: none is begun, routed again or pickaxed for while a shooter sees the body or a spawner is awake beside it (`wart_dig_held`, `cover::unsafe_to_work`; noted "wart tunnel held: not safe"), and the bot walks to the nearest cover cell (`cover::cover_cells`, at most `WART_COVER_WALKS` a leg; noted "wart tunnel held: to cover at") so the tunnel begins near where it was chosen, the leg waiting instead of ending (issue 85g: a tunnel is minutes of digging in one place, and race 47365956794's b03 burned to death in one re-routed with a blaze in touch). A tunnel's floor reached starts the leg again (its clock and task count; the cap was held off while it tunnelled), and the search waits `WART_LOOK_TICKS` for a look round before it walks ("the leg starts again, a look round first"). The rest (`brew_mix`) runs on safe ground only (`cover::unsafe_to_work`). It crafts a stand at a table it places ("place CraftingTable for a brewing stand", a held table used) and places the stand, which memory watches. With no table at hand or held and no four planks, it waits for one (`awaiting_table`, "brewing waits for a table") instead of ending: a log held is made planks, one seen within `TABLE_WOOD_REACH` is dug, and with none seen it takes up to `TABLE_FOREST_LEGS` explore legs for a Nether forest ("brewing: a leg to look for Nether wood", `table_forest`). The table should not have to be found there: since issue 85e a crafting table, or four planks, is Nether entry stock (`config/keep.toml`'s `crafting_table` row, [[keep-rule]]; `Plan::entry_table` at the lit portal, after the kit, takes a seen table along; noted "nether entry: ..."). It crafts blaze powder, brews the water awkward, then brews the awkward fire resistant if magma cream is held. The leg is capped at `LEG_CAP_TICKS` and `LEG_TASKS`. At the end it carries the table along again and writes "brewing over: why" with the counts.
- **The brew** (`Brew`) uses the shape of a smelt and believes only the window. It puts in one powder unless the stand is already fuelled, then the `from` potions one at a time (a potion stacks to one), then one ingredient. It waits for the brew time and its slack, then shift-clicks each result out.
- **The drink** (`drink_step`, ahead of every always-row) drinks fire resistance, when the effect is not on, before the lava reaches the body. The triggers, in order: alight out of lava; in lava (the last resort); lava at the door; seen lava within `lava_near` of the feet (`lava_near`, exposed faces only); a blaze spawner on record within `spawner_near`; a task named in `lava_work` (a cast). A drink begun in lava cost 15.5 -> 6.6 health in development race 46896620420 (main, 2026-12-02: drink earlier). It drinks healing at the danger line. It holds the potion by what the potion names (`hold::toward_potion`) and is done when the effect shows or the use finishes. Its notes are "drink <potion>" with the reason, then "drank <potion>".
- **Proven on a real server**, with development starts only: `dev-brew` (race 46891802635) brewed 3 awkward potions, then 3 fire resistance, at a stand it crafted and placed. `dev-drink` (race 46896620420) drank in lava, the effect came on, and no lava hit landed after it.

## Not reached
- **Healing** needs a glistering melon slice: a melon slice from a jungle or a village farm, and gold nuggets. No stage passes a melon.
- **Slow falling** needs phantom membrane: phantoms come only to a player who has not slept for three nights, and they fly. The bot hunts neither.
- **Regeneration** brews from a ghast tear (also in the jar's mixes). A ghast is not hunted.
