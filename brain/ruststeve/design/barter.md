---
title: The barter
description: How the bot trades gold ingots to piglins for ender pearls (plan::barter, issue 82) - a top-up to the hunt, gated by the jar's odds - with gold counted, gold dug only when seen exposed and no piglin is in the anger box, golden boots worn on the feet only, open by default (walked to a calm piglin and given by hand; the window stand a piglin cannot follow into is the switch's other side), ingots given to several piglins at once, and stop rules that hand back to the hunt.
type: reference
tags: [plan, pearls, piglins, barter, gold, rules]
aliases: [barter, barter_step, piglin trade, window stand, golden boots, Task::Give]
status: draft
lastUpdated: 2026-12-06
verifiedAgainst: ruststeve@d05f168a
sourceRefs:
  - "ruststeve:crates/plan/src/barter.rs#pub fn barter_step(&mut self, w: &World, tick: u64) -> Option<Controls> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn dig_guard(w: &World, c: [i32; 3], feet: [f64; 3], r: &BarterRules) -> Option<(i32, f64)> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn feet_step(w: &World, want: ItemKind) -> Feet {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn source(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<Source> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn seen_gold(w: &World, r: &BarterRules) -> Vec<[i32; 3]> {"
  - "ruststeve:crates/plan/src/barter.rs#pub fn table_recipe(w: &World) -> Option<&'static data::types::Recipe> {"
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
6. `craft`: a gold block into 9 ingots (2x2); 9 nuggets into an ingot at a table (3x3). The table is a held one placed first, else one made from held planks, else planks made from a held log (`table_recipe`). Golden boots (4 ingots, a table) are made when no piglin-safe piece is worn or held and the ingots held cover the boots plus `trades_min` throws (the census: the boots took 4 of about 7.6 ingots at typecraft). The counts come from the generated recipes, not from literals. With no table held, near or makeable, nuggets make no ingot: the barter ends (`out`), and does not start (a `barter end: no table` note; rods_7's bots hold 6 nuggets and no wood).
7. `boots`: golden boots held, not worn, go on the feet slot.
8. `gold`: fewer ingots than the trade needs (one with boots; without, the boots' four and `trades_min` throws), and a cheap source (below). No dig once the pickaxes held are down to `pick_reserve` uses (`barter dig held: pickaxe reserve`).
9. `stand`: first the table it crafted at taken along (`barter table along`) and a partner farther than `partner_near` walked to by a reversible route (`barter walk to the partner`, wall 8); no site ends the barter. Then find the stand, walk to B, build it, mend it (`barter stand` once built).
Open (`[barter] stand = false`, goals.toml's own since wall 16, 2026-12-04: 4 of 6 stand barters ended `wait`, the partner never by O): no stand; O is the bot's own position. With no calm piglin within `give_reach` in sight, the nearest one within `start_near` is walked to within `open_reach` (2.5, a right-click's reach) by a reversible route, `open_walks` (12) a barter (`barter open walk`, `barter open walk refused`), then `wait` as below. Tests `open_a_calm_piglin_by_the_bot_is_given_by_hand_with_no_stand`, `open_a_partner_far_off_is_walked_to_then_waited_for`.
10. `throw`: in B (open: where the bot stands), the stand built, a piglin-safe piece worn, the cursor empty, and a calm adult piglin within `give_reach` of O, in sight. The row begins `Task::Give` (82-machine's `give.rs`, which writes `give sent` and `give done`/`give failed`). It is `How::Hand`, a right-click, when the piglin is within `hand_reach` of the eye, else `How::Drop`, a drop toward it. A give again is always a drop.
11. `wait`: in B, looking out of the window. With no calm adult piglin by O in sight for `partner_wait`, the barter ends.

A barter starts with a calm adult piglin the bot sees (`seen::entity_seen`, the sight rule of #102; every partner the barter picks, start, stand and throw, passes it, and one in range but out of sight is noted once, `not in sight, never a target: Piglin <id>` with "a barter partner", test `a_piglin_out_of_sight_never_starts_a_barter`) within `start_near` (32; the census saw one within 32 in 21 to 52% of samples at the fortress snapshots, almost never within 16) and the ingots held plus the cheap gold in sight enough for the trade. With a seen partner but too little gold (the ingots held and reachable plus the cheap gold in sight short of the boots and `trades_min` throws), it notes `barter not started: gold short` once a `note_every`, with what it holds, reaches and sees against what it needs.

## Gold, never by X-ray

A barter craft waits `craft_settle_ticks` after two failed tasks in a row and none is begun at `craft_fails_max` (wall 11: a burst of crafts on landing slots ended a run `stuck`; `barter craft held: settling`, `barter craft given up: failures in a row`). When seen safe gold is passed by, `barter gold passed` says whether it was priced out or given up.

**The supply** (`barter_supply`, `[barter] gather`, wall 3): out of a barter, in the Nether, between tasks or at the first step of a new travel leg (`barter supply between legs`, wall 9: a task's end and the next one's start fall in one step, so the search never left an idle step), with no barter danger: golden boots made early once the gold held makes their 4 ingots and a table is at hand (`barter boots early`), and a seen gold source within `dig_reach` of the eye, priced at no more than `gather_ticks_per_ingot`, dug from where the bot stands while under `gather_ingots` are held (`barter gather`, then `barter gold mined`). With none in reach, it walks only by `gather_walk`'s three rules (wall 4): one walk to a cluster, so a source walked to and still out of reach gives up its clump (`barter gather cluster given up`); no live piglin within `piglin_clear` of the gold (`barter gather walk refused: piglin near`); and a found route whose every move reverses, with no fall of more than one block (`no_way_back`; `barter gather walk refused: no way back`). The first gather walked to any cheap source, and in race 46834522024 eight of 14 bots followed those walks into one ledge nook on a cliff face beside a piglin-guarded cluster, where every route out was refused to the cap. Seen gold held back only by `pick_reserve` has the gather make a stone pickaxe from held makings, by at most `pick_tasks` tasks in a run (`barter pickaxe`, wall 7), and a table the barter placed is taken along after its crafts (`barter table along`). With the supply on, a barter start counts gold in hand only, not gold in sight. Neither a gather nor a start begins unless it is quiet (`barter_quiet`, wall 5): health over `danger_health` (wall 10: under food 18 health never mends, and the old `engage_health` line held a bot at 8.9 for 26,000 ticks; `barter quiet under engage health`), no shooter in range (`cover::shooters`) and no hit in `quiet_ticks`, so the planner's cover, rest and defend rows answer first (`barter held: not quiet`). The gather never takes gold more than one under the feet's level, in the column under the feet, or with lava in the 26 cells round it (`lava_by`, wall 6: the sim's real Nether exit, `barter gather refused: under the feet or by lava`). Without it no bot ever held the 7 ingots a start needs (race 46818611742: 0 starts, 0 gold mined in 14 bots).

Seen gold with no walk to it, within `gather_cut_reach` on the plane, is cut toward (`gather_cut`, wall 30; `barter gather cut toward`), at most `gather_cuts` cuts a cell, but only once the stage reaches `rods_7` (wall 35; `barter gather cut held: before the rods`): before the rods the fortress comes first, and the sim's real Nether exit spent its 12,000 ticks on 11 cuts and never reached the bricks (probe 47607101495).

**Measured (parked, 2026-12-06).** From typecraft `rods_7`, barter on reached `pearls_12` in 0 of 18 real runs (cap 72,000 x16, 144,000 x2) and off in 0 of 16, so the issue's median comparison has no reachers on either side; the record and the named dependency are in `docs/problems/barter.md`. So `[barter] enabled` is **off** in `config/goals.toml` by default (the director, 2026-12-06): `barter_step` returns before any row, and `structures` treats no bot as barter-ready; the tests switch it on.

**The race gate: `[barter] dig_gold` is on (2026-12-01).** The gold memory held before gen-xray was recorded under the old neighbour rule (a face next to any air, sealed pockets too: wall 2); a far-fortress bot remembered 3,900 to 7,100 ores by the end of a run, many of them only by sealed-pocket faces (probe 46184708796). gen-xray's seen rule (main b310d7d3, PR #95) admits a new sighting only from a source that saw it, and gen-seeded (PR #101) keeps a snapshot's seeded sightings out of every index (`in_column` included) until a source of this run admits them. With both in main, `seen_gold` offers seen gold only, so the switch is on in goals.toml. Off, `barter_survey` offers nothing: the barter trades only gold in hand, and a barter with no gold ends `barter end: out` with "no gold in hand, dig off" (test `with_dig_gold_off_only_gold_in_hand_is_traded`, on a table with the switch off).

Gold is counted in ingots, nuggets and blocks (`Gold::worth`). Gold seen is `seen_gold`: nether gold ore within `gold_radius` (64) on the plane and `gold_dy` (8) up or down, read again once a `gold_every`. It comes only from the shared sight rules, with no exposure test of its own: memory's sightings (`BARTER_WATCHED`, recorded only with an exposed face) still standing in the world, and `exposed_near` for what is in view. What counts as seen is theirs to decide, and gen-xray tightens it there for every kind, gold included. gen-xray (main b310d7d3) closes the sealed-pocket gap (wall 2, `docs/problems/barter.md`): an ore beside a pocket no source sees is neither remembered nor chosen (`a_gold_ore_beside_a_sealed_pocket_is_never_remembered`, `gold_ore_beside_a_sealed_air_pocket_is_never_chosen`). The census found exposed ore in clumps at the bot's own height: 17 at the typecraft fortress and 41 at far-fortress, median gap 1. Gold blocks are skipped (`gold_blocks = false`): they need an iron pickaxe and stand in bastions by brutes. A source must be harvestable with a held tool and cost no more than `max_ticks_per_ingot`. Its cost is the walk at `walk_blocks_per_tick`, shared by the exposed ores within `clump_radius` of it, plus its own break time, over its yield (`ore_nuggets` / 9). `Survey::cheap` counts the ores within that price, whether held back or not: the gold in sight that gates the boots and the start. The read is bounded by the reach and the band, kept to the nearest `gold_wanted` (32), and cached for `gold_every` ticks; a row only prices the cached cells. A cell walked to `gold_tries` times without being dug, or with no route to it, is dropped for the run (`barter gold dropped`): an ore whose only air face is a sealed pocket is never reached.

Breaking a block in `#guarded_by_piglins` angers every idle piglin whose box meets the bot's box grown 16 on every axis, sight or none, for 600 ticks (probe 46182032410). So `dig_guard` refuses such a dig with any piglin in that cube. One admiring is busy and is not counted. It is read at the pick, from the ore's open face, and on every tick of the dig, the finishing tick included. A dig it holds back, or stops mid-way, is noted `barter dig held` with the piglin and its distance. A dig done is noted `barter gold mined`.

## Boots, the feet slot only

`feet_step` is the barter's own swap; it never touches #80's equip hooks or the head slot. It takes three clicks: pick the boots up, click the feet slot (the old pair comes back on the cursor), and put the old pair down in a free slot. When the feet are bare, it is one quick move. The click that lands the pair is noted `barter boots on` or `barter boots off`, with the slot and both items. Any one golden piece in any armour slot keeps piglins neutral (jar), so a worn golden piece counts. With no better boots held, the golden pair stays on: it is the best the bot has.

## The stand

The burrow's line ([[pearl-hunt]]): B is the bot's cell, two high; M is the mouth cell; O is outside, where a piglin stands. The mouth is a window, M's head cell. A full block sits under it (the sill) and one over it (the roof), so the mouth is one cell high and a piglin (1.95 tall) cannot stand in it. The shell is 12 blocks at most: the floor under B, the sill, B's sides and back at the feet and the head, the window's sides, and the roofs over B and the window. It is built of held filler (`pearls::BURROW_BLOCKS`), at most `stand_blocks_max`. The site is the cheapest among the nearest `stand_choices` (blocks to place plus half the distance), with the mouth toward the piglin. It is refused with lava within `lava_near` of B, or a `#piglin_repellents` block within `repellent_xz`/`repellent_y` of O (piglins avoid those).

A piglin throws its trade at the nearest visible player's position + (0, 1, 0), at 0.3 a tick, with a 10-tick pick-up delay (jar). From O that goes through the window into B or onto the sill, both inside the pick-up box. Every take of an item near the bot is read from `World::item_takes` (82-machine), which names the collector. After the first throw, the bot's own take is noted `barter got <item> x<n>`, and its pearls count toward the end's pearls per ingot. A piglin's take of the loot is noted `barter loot taken back <item> x<n>`. The ingot a drop gave, taken by its piglin, is the trade itself and is not noted. The parity row p04-barter-window (run 46187613840) built this stand on a real server with golden boots on. There the bot right-clicked through the window, the piglin threw gravel x13, the bot took it from B once the pick-up delay ended, and the piglin took nothing back.

## Progress invariants

- A give whose ingot is still held after `give_wait` goes again as a drop, `give_tries` times; then the barter ends (`barter end: throw`). Before wall 13 every drop read as still held: the server sends no slot update for a drop, and the world now predicts it (`Act::DropOne`).
- The ingot leaving is `barter gold thrown to piglin <id>` (ingots thrown, ingots left). The admire (119 ticks) and the loot's flight (`loot_ticks`) are waited before the next give, unless `parallel` (wall 17): with another calm piglin within `give_reach` of O, the next ingot goes to it at once (`barter give parallel`), and a piglin given one is busy (never given again) until its admire and loot are over (`open_parallel_a_second_calm_piglin_is_given_while_the_first_admires`).
- Stall and cap (row 4). Gold walks are priced before they start.
- `barter end: <row>` gives the reason, ingots thrown, pearls got, pearls per ingot, gold mined, what was got and the ticks spent. The hunt goes on. A new barter needs `again_ticks` since the last end, and there are at most `starts_max` in a run.

## The hook (the lead's)

Two pieces of lib.rs belong to the barter, each in its own `// >>> barter (82)` block: `pub mod barter;` and `Plan::barter: BarterState`. The dispatch call is the lead's. While `barter_on()` it runs ahead of `pearls_step`: `Some(c)` is the barter's controls; `None` lets the task in hand run: a barter task, the give among them.

## Unverified

None of this has run on a real server. The parity rows p01 to p03 (82-machine) have to settle these points:
- whether the window keeps loot from a piglin's pick-up box (its box grown 1 sideways reaches about 0.5 into M's half of the sill);
- what pitch makes a drop clear the sill (`throw_pitch`);
- whether a drop or a right-click is taken through the window.

Loot that lands outside, at O or beyond, is not collected yet.
