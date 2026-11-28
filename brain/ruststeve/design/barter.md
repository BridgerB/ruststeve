---
title: The barter
description: How the bot trades gold ingots to piglins for ender pearls (plan::barter, issue 82) - a top-up to the hunt, gated by the jar's odds - with gold counted, gold dug only when seen exposed and no piglin is in the anger box, golden boots worn on the feet only, a window stand a piglin cannot follow into, one ingot at a time, and stop rules that hand back to the hunt.
type: reference
tags: [plan, pearls, piglins, barter, gold, rules]
aliases: [barter, barter_step, piglin trade, window stand, golden boots, Offer]
status: draft
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@b27b3358
sourceRefs:
  - "ruststeve:crates/plan/src/barter.rs#pub fn barter_step(&mut self, w: &World, tick: u64) -> Option<Controls> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn dig_guard(w: &World, c: [i32; 3], feet: [f64; 3], r: &BarterRules) -> Option<(i32, f64)> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn feet_step(w: &World, want: ItemKind) -> Feet {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn source(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<Source> {"
  - "ruststeve:config/goals.toml#max_ticks_per_ingot = 240"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[pearl-hunt]]"
  - "[[progress-invariants]]"
  - "[[rule-tables]]"
---

# The barter

Issue 82: piglins trade an ender pearl for a gold ingot at weight 10 of 469, two to four at a time, so 0.064 pearls an ingot and about 15.6 ingots a pearl (82-jar's jar facts, probe 46181408588, `docs/problems/barter-observe.md`). The hunt ([[pearl-hunt]]) made 3 pearls in 11,360 ticks on its best real run (race 45621953332 lane 1), about 3,790 ticks a pearl, so an ingot is worth about 240 ticks of the hunt. The barter is therefore a top-up, as the director ruled: it throws the gold the bot holds, and the gold seen exposed near enough to cost no more than `[barter] max_ticks_per_ingot` ticks an ingot. It is never a long gold hunt. If the jar or the hunt's rate changes, that one number moves and the planner works either way.

## Rows

`plan::barter` is a rule table read whole, like the hunt's ([[rule-tables]]). The rows are tried in order each tick, and the row that acts is noted (`barter row <id>`) when it changes:

1. `off`: no barter on. Only the boots rule runs. Golden boots go on while a piglin is within `piglin_near` in the Nether. Once none is within `piglin_clear`, the best boots held (netherite, diamond, iron, chain) go back on.
2. `danger`: health at or under `danger_health`, a hit from a piglin or a brute, or a brute or an aggressive piglin within `anger_radius` in sight. The barter ends; it never fights.
3. `done`: `pearls_wanted` pearls held.
4. `stall`: nothing gained (no throw, pick-up, gold mined or craft) in `stall_ticks`, or the barter has run past `cap_ticks`.
5. `out`: no ingot held or makeable, and no cheap gold.
6. `craft`: a gold block into 9 ingots (2x2); 9 nuggets into an ingot at a table (3x3, a held table placed first); golden boots (4 ingots, a table) when no piglin-safe piece is worn or held. The counts come from the generated recipes, not from literals.
7. `boots`: golden boots held, not worn, go on the feet slot.
8. `gold`: fewer ingots than the trade needs (one, plus the boots' four when the bot has no boots), and a cheap source (below).
9. `stand`: find the stand, walk to B, build it, mend it (`barter stand` once built).
10. `throw`: in B, the stand built, a piglin-safe piece worn, the cursor empty, and a calm adult piglin within `give_reach` of O, in sight. The row sets `BarterState.give` to an `Offer { entity, slot, hand }`; the plan's hook turns it into `Task::Give` (82-machine's `give.rs`). `hand` means a right-click: the piglin is within `hand_reach` of the eye. Otherwise the ingot is dropped toward it.
11. `wait`: in B, looking out of the window.

## Gold, never by X-ray

Gold is counted in ingots, nuggets and blocks (`Gold::worth`). A source is a nether gold ore or a gold block from `exposed_near` (a face open to the air, the shared helper; never a scan of hidden blocks). It must be in `gold_radius`, harvestable with a held tool (a gold block needs an iron pickaxe), and within `max_ticks_per_ingot`: the walk at `walk_blocks_per_tick` plus the dig's break time, over its yield (`ore_nuggets` / 9, or 9 for a block).

Breaking a block in `#guarded_by_piglins` angers every idle piglin whose box meets the bot's box grown 16 on every axis, sight or none, for 600 ticks (probe 46182032410). So `dig_guard` refuses such a dig with any piglin in that cube. One admiring is busy and is not counted. It is read at the pick, from the ore's open face, and on every tick of the dig, the finishing tick included. A dig it holds back, or stops mid-way, is noted `barter dig held` with the piglin and its distance. A dig done is noted `barter gold mined`.

## Boots, the feet slot only

`feet_step` is the barter's own swap; it never touches #80's equip hooks or the head slot. It takes three clicks: pick the boots up, click the feet slot (the old pair comes back on the cursor), and put the old pair down in a free slot. When the feet are bare, it is one quick move. The click that lands the pair is noted `barter boots on` or `barter boots off`, with the slot and both items. Any one golden piece in any armour slot keeps piglins neutral (jar), so a worn golden piece counts. With no better boots held, the golden pair stays on: it is the best the bot has.

## The stand

The burrow's line ([[pearl-hunt]]): B is the bot's cell, two high; M is the mouth cell; O is outside, where a piglin stands. The mouth is a window, M's head cell. A full block sits under it (the sill) and one over it (the roof), so the mouth is one cell high and a piglin (1.95 tall) cannot stand in it. The shell is 12 blocks at most: the floor under B, the sill, B's sides and back at the feet and the head, the window's sides, and the roofs over B and the window. It is built of held filler (`pearls::BURROW_BLOCKS`), at most `stand_blocks_max`. The site is the cheapest among the nearest `stand_choices` (blocks to place plus half the distance), with the mouth toward the piglin. It is refused with lava within `lava_near` of B, or a `#piglin_repellents` block within `repellent_xz`/`repellent_y` of O (piglins avoid those).

A piglin throws its trade at the nearest visible player's position + (0, 1, 0), at 0.3 a tick, with a 10-tick pick-up delay (jar). From O that goes through the window into B or onto the sill, both inside the pick-up box. Each pick-up after the first throw is noted `barter got <item> x<n>`, and pearls are counted for the end's pearls per ingot.

## Progress invariants

- A give whose ingot is still held after `give_wait` goes again as a drop, `give_tries` times; then the barter ends (`barter end: throw`).
- The ingot leaving is `barter gold thrown to piglin <id>` (ingots thrown, ingots left). The admire (119 ticks) and the loot's flight (`loot_ticks`) are waited before the next give.
- Stall and cap (row 4). Gold walks are priced before they start.
- `barter end: <row>` gives the reason, ingots thrown, pearls got, pearls per ingot, gold mined, what was got and the ticks spent. The hunt goes on. A new barter needs `again_ticks` since the last end, and there are at most `starts_max` in a run.

## The hook (the lead's)

Two pieces of lib.rs belong to the barter, each in its own `// >>> barter (82)` block: `pub mod barter;` and `Plan::barter: BarterState`. The dispatch call is the lead's. While `barter_on()` it runs ahead of `pearls_step`: `Some(c)` is the barter's controls; `None` lets the task in hand run (a barter task, or the `Task::Give` started from `give.take()`).

## Unverified

None of this has run on a real server. The parity rows p01 to p03 (82-machine) have to settle these points:
- whether the window keeps loot from a piglin's pick-up box (its box grown 1 sideways reaches about 0.5 into M's half of the sill);
- what pitch makes a drop clear the sill (`throw_pitch`);
- whether a drop or a right-click is taken through the window.

Loot that lands outside, at O or beyond, is not collected yet.
