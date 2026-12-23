---
title: The iron search
description: What an iron mine row does with no exposed iron in reach (plan::iron) - looks round for ore and caves by the one sight rule, walks to ore in sight, walks into or digs toward caves seen, rises out of deepslate and cuts strips only into fresh rock at the band, each mode on a progress budget that spends it and hands over; within strict no X-ray.
type: reference
tags: [plan, mine, iron, strip, cave, progress-invariant, no-xray]
aliases: [iron search, IronSearch, IronRules, strip, fresh rock, fresh_heading, cave_near, cave_cell, look round for iron, ore in sight, mode spent, rise to the band, strip turned, no fresh rock on any heading]
status: verified
lastUpdated: 2026-12-23
verifiedAgainst: ruststeve@fd50078e
sourceRefs:
  - "ruststeve:crates/plan/src/warden.rs#pub fn alarm(w: &World, body: [f64; 3], tick: u64) -> Option<Alarm> {"
  - "ruststeve:crates/plan/tests/warden_leave.rs#fn a_warden_heard_near_under_rock_sends_the_bot_up() {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn fresh(w: &World, feet: Cell, dir: (i32, i32), ahead: i32) -> bool {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn cave_cell(w: &World, (x, y, z): Cell) -> bool {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn cave_seen(w: &World, _eye: [f64; 3], c: Cell) -> bool {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn look(w: &World, eye: [f64; 3], turn: u64, rules: &IronRules, kinds: &[BlockKind]) -> Look {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn spent(&mut self, rules: &IronRules, tick: u64) -> Option<(Mode, String, String)> {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn next_strip("
  - "ruststeve:crates/plan/src/iron.rs#pub fn iron_search("
  - "ruststeve:crates/plan/src/iron.rs#fn iron_ore("
  - "ruststeve:crates/plan/src/iron.rs#pub fn canopy_down(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn canopy_over_trunk(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/iron.rs#fn canopy_trunk(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn climb_fall(&mut self, w: &World, tick: u64) -> Option<physics::Controls> {"
  - "ruststeve:crates/plan/src/seen.rs#pub fn source(w: &World, c: Cell) -> Option<sight::Source> {"
  - "ruststeve:crates/bot/tests/no_xray.rs#fn no_target_in_rock_never_seen() {"
  - "ruststeve:crates/plan/tests/iron_search.rs#fn the_search_never_holds_a_target_in_rock_it_has_not_seen() {"
  - "ruststeve:crates/plan/tests/iron_search.rs#fn a_look_sees_iron_on_a_cliff_and_never_the_ore_inside_it() {"
  - "ruststeve:config/goals.toml#Feet under this cut stairs up, so strips run in stone"
  - "ruststeve:crates/plan/src/iron.rs#pub fn dark_near(sculk: &[Cell], c: Cell, margin: i32) -> Option<Cell> {"
  - "ruststeve:crates/plan/src/iron.rs#pub fn iron_dark("
  - "ruststeve:crates/plan/tests/iron_search.rs#fn sculk_never_seen_steers_nothing() {"
  - "ruststeve:config/goals.toml#dark_margin = 16"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[veins-and-flint]]"
  - "[[stairs-down]]"
  - "[[progress-invariants]]"
  - "[[strict-no-xray]]"
---

# The iron search

Generality item B, wall G3 of `docs/problems/seeds.md`; the problem file is `docs/problems/iron-search.md`. From `stone_pickaxe`, gear needs about 22 iron and the kit 7 more, and with strict no X-ray the bot mines only iron it has seen with an open face.

## Key files
- `crates/plan/src/iron.rs`: `IronRules` (`[iron]` in `config/goals.toml`), `Mode` (closed: `Ore`, `Cave`, `Strip`), `Run`, `Look`, `IronSearch` (on the planner as `Plan::iron`), `look`, `fresh`, `fresh_heading`, `cave_cell`, `cave_near`, `IronSearch::next_strip`, `IronSearch::spent`, `Plan::iron_search`, `Plan::iron_saw`.
- `crates/plan/src/lib.rs`: two `// >>> iron search (gen)` blocks in `Plan::mine`: the iron `exposed_near` admitted is counted (`iron_saw`), and the search runs for an iron row after the walks and the dig toward exposed ore, before the stairs down (above the depth) and the old level tunnel (at it).
- `crates/plan/tests/iron_search.rs`: one hand-built world for each choice, each budget and each no-X-ray guard.

## Why
The old fallback at the depth was `Stairs::level` on the held heading, which a tunnel that ends "done" never turns: at a face it could not cut it turned back into its own tunnel and walked it (2,727 of 3,711 "cut 6 stairs" tunnels of race 46130982111 under 100 ticks, nothing dug). #78's relay on main (46213513160, before the search) spent 159,020 of typecraft's bot ticks after the stone pickaxe in such tunnels, 97,700 more walking to ore; the 13 bots gained about 20 raw iron each in some 50,000 ticks, and none made the kit.

## How it works
For a row whose blocks name iron ore, when no exposed iron in reach has a walk or a dig toward it. Every choice writes a note whose prefix names its mode (the judge greps them): `iron search: seen:` (ore or a cave a look or the mine saw), `iron search: ore in sight:`, `iron search: cave in sight:`, `iron search: strip:` (the rise, the strip's begins, turns and stairs), `iron search: mode now:`, `iron search: mode spent:`, `iron search: deep dark:`, and once at the run's close `iron search: run total: ore seen N` with every count (`Plan::iron_close`).
0. **A look round** every `look_every` (100) ticks: `look_rays` (256) rays of `memory::sight::fan` (turned each look) out to `look_reach` (64), each stopping where `memory::sight::passes` stops, the world's own look rule. Iron ore a ray stops on within `ore_reach` (64) is iron seen ("iron search: seen: ore at …"); the first cave cell a ray passes inside the band (-24 to 56), 24 or more off on the plane, is a cave seen ("iron search: seen: cave at …"). From the surface this sees cliff and hillside iron and ravine floors; underground, cave walls.
1. **Ore in sight** (`Mode::Ore`): the nearest iron a look saw, not refused, is walked to (`Walk::to_dig`, "iron search: ore in sight: walk to …"), unless the route runs out of ground out of reach of it (`Walk::enclosed_short`, "… refused: ends short", counted `ore_short`); with no route it is dug toward (`Plan::dig_toward`, stairs up allowed, "iron search: ore in sight: dig toward … (cut n of 8)") and given up after `ore_cuts` (8) or when no cut is left ("iron search: ore in sight: given up at …"). Once near, `exposed_near` judges the ore again and the mine takes it.
2. **Caves in sight** (`Mode::Cave`): a cave a look saw, still a cave and in reach, else `cave_near`'s rings (every `cave_every` 200 ticks, 24 to 48 off, within 12 of the feet), each candidate admitted by `seen::source` (a ray, the eye's flood or the trail), at most `cave_rays` (64) judged a search. Walked into ("iron search: cave in sight: walk into …"), or dug toward with no route ("iron search: cave in sight: dig toward …", given up after `cave_cuts` 8). A taken cave and the look's cave cells within `cave_apart` (16) of it are not sought again. Caves are sought from the surface and on the way down, not only at the depth.
3. **At the depth only**: feet under `rise_below` (8, where vanilla's deepslate gradient ends) cut `Stairs::up` ("iron search: strip: rise to the band from y …"). Then the strip (`Mode::Strip`): a heading is fresh when its first level step passes `stairs::refusal` and none of the feet and head cells of its next `fresh_ahead` (3) columns is seen open (`seen::source`; the bot's own tunnel is on its trail, so it is never fresh; unseen air is rock). `fresh_heading` tries the wanted heading, a quarter right, a quarter left, then back. A strip ends after `strip_len` (24) blocks (turned a quarter, left and right in turn, so strips step across new rock and never close a square), after `strip_stalls` (2) tunnels no further along, when the cells ahead are open, or when the feet leave its line. With no fresh rock on any heading: stairs down while the feet are over the depth and the rise line plus six, else up ("iron search: strip: stairs down for fresh rock"); a second one near an earlier one (nearer than `boxed_near` 6, within `boxed_ticks` 3,000, strips begun between or not) relocates (`boxed_again`; the judge race 46231410438 saw bots shuttle their own staircase between two such places).
4. **The progress invariant per mode** (`Run`, `IronSearch::spent`): the mode in hand keeps the tick of its last progress (a new iron seen in reach, by a look or `exposed_near`, or a raw iron gained) and the strip blocks cut since. Past `ore_budget` (2,400 ticks), `cave_budget` (2,400 ticks) or `strip_budget` (96 blocks) / `strip_ticks` (6,000) with no progress, the mode is spent ("iron search: mode spent: … N ticks and N strip blocks since the last iron, N ore seen in its N ticks; …"): ore in sight is given up, caves rest `cave_rest` (6,000) ticks, the strip hands the place to the relocation (`Plan::give_up`). A change of mode is noted ("iron search: mode now: strip", why "from cave in sight").


**The other rows** (coal, gravel; G3): their level tunnel at the row's depth takes the strip's fresh-rock rule (`Plan::fresh_tunnel`): the held heading while `fresh`, else the first `fresh_heading`, held (`heading_of`), noted "fresh tunnel: turned to …"; none fresh relocates ("fresh tunnel: no fresh rock on any heading at …"). The old tunnel walked the bot's own tunnel again (judge race 46231410438: 629 of 767 coal tunnels cut nothing).

**The iron-kit aim's stock** (G3, `Plan::kit_stock`, `stock_logs` 8 and `stock_ticks` 6,000 in `[iron]`): a bare bot at the surface holds eight logs before its first descent, as the race aim's clean flow holds twelve; one that starts under rock or with a pickaxe is never sent for them. Without it the judge's kit bots climbed back up for planks (51,000 ticks) and bots with every pickaxe worn out cut stairs up by hand.

**The shot hold** (G3, `Plan::shot_hold`, `hold_health` 13 and `hold_clear` 200 in `[iron]`): at the head of every mine row, hurt with a skeleton near, the bot holds out of the shooters' sight, never in the open: seen, it walks to cover (`cover::cover_cells`) or digs in away from the nearest; it works on when health is back over the line or no shooter has been near for 200 ticks. Judge race 46810170999 lost 23 bots to arrows before the kit, walking back out to ore between retreats.

**The crown** (G3 and fx-stall, `Plan::canopy_down`, `canopy_drop` 3, `canopy_trunk_reach` 3 and `canopy_trunk_rise` 4 in `[iron]`): on a crown's leaves over its trunk (they end on a log seen) the wood choice digs them before any walk to a log (`Plan::canopy_over_trunk`, "canopy: down onto the trunk at"): walks to the logs below that claim a route and fail at once had walked the bot off the trunk again. On a tree's crown with no walk to a log, the leaves under the feet are dug when the fall after is at most 3 open cells onto a floor seen ("canopy: dig the leaves under the feet"). Over a longer fall the bot walks over the crown to the cell over the trunk, where the leaves under the feet end on a log seen through them, and digs down from there, the trunk a log at a time ("canopy: to the trunk at", `canopy_trunks`). Race 47710628785's rs-l00-b02 and b03 spawned on a tall birch's crown at y 79, ten open cells over the ground, and stood there till no-progress.

**A fall from a log's climb** (fx-stall #196, `Plan::climb_fall`, `CLIMB_FALL_TICKS` 400): a fall hit within 400 ticks of a log walk on a route that climbs, while the task is that walk or a dig of a log, ends the task and refuses the trunk's column for the run (`fall_columns`: every log within `AREA_RADIUS` of it on the plane, at any height, in `Plan::refused_now`; a relocation keeps it) ("climb fell: log area refused for good", `climb_falls`). The log choice also takes no route that climbs at or under `danger_health` ("log climb refused: danger health"). A sphere round the log was not enough: race 47809865200's rs-l00-b01 climbed the same jungle trunk 16 higher after its fall and died. Race 47695350599's rs-l03-b09 and b10 climbed the same jungle trunk's vines after every fall, five and eight times, to their deaths; with the rule (race 47786678501, 8 bots on that snapshot) it fired 3 times, each bot falling once.
## The deep dark
- #78's relay: all 7 warden deaths were on pale-garden at iron depth (y 7 to 13), in the deep dark; one in the old tunnel, one walking to iron ore.
- **Sculk seen** (`is_sculk`: sculk, both sensors, the shrieker, the catalyst, the vein): a look's ray that stops on one, or passes a vein (it has no shape), records it (`IronSearch::sculk`, two apart, 512 kept); a new deep dark is said once ("iron search: deep dark: sculk seen at …").
- **The margin** (`dark_margin` 16: a sensor hears within 8, a calibrated one within 16, a shrieker answers a sensor within 8 of it): ore `exposed_near` admitted within it is refused for the mine's walks and digs (`Plan::iron_dark`, "iron search: deep dark: ore refused at …"); ore and caves a look saw within it are never targets ("… cave refused at …"); a strip heading whose next six cells come within it is skipped ("iron search: deep dark: heading … refused"); feet within it relocate ("iron search: deep dark: relocate from …").
- **A warden called: leave** (#201, docs/problems/warden.md, `crates/plan/src/warden.rs`): the margin above is for sculk seen; a shrieker set off or a warden heard is the alarm itself. At any choice in the overworld under rock, a warden sound (`entity.warden.*`, `block.sculk_shrieker.*`; not a sculk sensor's click alone, which only wakes a shrieker) or a shriek level event within `ALARM_RANGE` (32) heard in the last `ALARM_TICKS` (1,200: a warden with nothing detected digs back down after 60 s) puts the bot on the stairs up toward the open sky (`Plan::warden_leave`, first in `decide`), noted "warden: leave the deep dark" once an alarm. Race 47778094173 rs-l06-b04 heard a shriek at 7 and the warden at 10 and dug ten more stairs tasks before a sonic boom.
- **Sculk seen: leave the level** (docs/problems/warden.md wall 2): the six bots a warden killed in 672 had all left on the shriek and gone back down when the alarm ended. `warden::sculk_leave` is a pure choice over places kept for the run (`Plan::deep_dark`, exposed sculk looked for under y 0 every 100 ticks, one place a 48 square, 16 kept, noted "sculk seen at …: leaving the level"): feet within `SCULK_AWAY` (48) on the plane of the nearest place take the stairs up until `SCULK_RISE` (24) over it, then a level tunnel away while in the `SCULK_BAND` (12) over that ("deep dark refused: stairs up from …", "… a level tunnel away from …"). It runs from `Plan::warden_leave` when no alarm is heard. Tests `crates/plan/tests/sculk_leave.rs`.
- Sculk no ray reached steers nothing (`sculk_never_seen_steers_nothing`). Never mining sensors or shriekers, and the warden as `never_fight`, are lead-70's, not here.

## No X-ray
- Every cell the search acts on was admitted by the one rule (`memory::sight`): a look's ray stops at the first block sight does not pass, so ore one block inside a cliff and a cave sealed in rock are never in a look; `cave_seen` and the strip's fresh rock ask `seen::source`. `defend::sight` (a line through cells seen exposed) is no longer used by the search (G3, the director's fence: `defend.rs` is not changed).
- Ore is mined only through `exposed_near`, which judges it again by `seen::source`.
- Guards: `a_look_sees_iron_on_a_cliff_and_never_the_ore_inside_it`, `a_look_sees_a_ravine_floor_from_its_edge_and_never_a_sealed_cave`, `the_planner_walks_to_iron_a_look_saw_and_never_to_ore_in_rock`, `the_search_never_holds_a_target_in_rock_it_has_not_seen` (plan, every aim and every kept target checked against sealed caves and ore each call), `a_cave_sealed_behind_rock_is_not_sought`, `unseen_air_ahead_is_rock_to_a_strip`, and the fleet guard `no_target_in_rock_never_seen` (bot, the closed loop against the model).

## Limits
- Not raced on this branch: the judging races (from spawn on the 8 seeds, `iron-kit` k/n paired against main) are lead-69's.
- A look's rays are the planner's own: they are not put on the world's trail (the world owns it), so `exposed_near` judges a looked ore again when the bot is near.
- A still bot's single look misses small far targets (256 rays put about 9 blocks between rays at 40); looks turn, so a 2 by 2 face 30 off is seen within about ten looks (the cliff test takes the union of 128).
- Coal and gravel rows keep the old tunnel.
- `IronRules` is read from its defaults; a test holds `[iron]` in `config/goals.toml` equal to them.
- Walking at mountain iron meets skeletons (7 of 14 pale-garden deaths, iron-search.md); the defence rows still answer them, nothing here adds to them.

## See also
- [[veins-and-flint]] - the mine rows and their depth.
- [[stairs-down]] - the staircase and the refusals a strip takes.
- [[progress-invariants]] - the rule the modes' budgets follow.
- [[strict-no-xray]] - the sight rule.
