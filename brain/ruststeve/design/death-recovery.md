---
title: Death recovery
description: After an unplanned death and the respawn, whether the bot walks back for what it dropped (the drops' worth in ticks against the walk, the 6,000-tick window, lava, fire, the void and a mob pack), and the trip back under a progress invariant that picks up the drops it sees (issue 81).
type: reference
tags: [recovery, death, respawn, plan, items, no-xray]
aliases: [death recovery, recovery, DiedAt, died_at, recover_gate, RecoverState, recover.toml, revive, respawn recovery, drops despawn, ItemEntity.LIFETIME]
status: draft
lastUpdated: 2026-12-03
verifiedAgainst: ruststeve@fba17d2
sourceRefs:
  - "ruststeve:crates/world/src/lib.rs#pub struct DiedAt {"
  - "ruststeve:crates/plan/src/recover.rs#pub fn judge(rules: &Rules, worth: &structures::Rules, died: &DiedAt, now: &Now) -> Judgement {"
  - "ruststeve:crates/plan/src/recover.rs#pub fn value("
  - "ruststeve:crates/plan/src/recover.rs#pub fn recover_gate(&mut self, w: &World, chosen: Task, tick: u64) -> (Task, bool) {"
  - "ruststeve:config/recover.toml#lifetime = 6000"
  - "ruststeve:crates/plan/tests/recover.rs#fn a_zombie_at_night_now_gone_is_taken() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[structures]]"
  - "[[chests]]"
  - "[[planner]]"
  - "[[world-value]]"
  - "[[strict-no-xray]]"
---

# Death recovery

Issue 81. A death ended every frontier race (`revive=false`). With `revive=true` the bot respawns and plays on, and on a server without `keep_inventory` (race.yml's servers) everything it held lies where it died for 6,000 ticks. A player goes back for it. Never a death as a plan: this decides only what the bot does once one has happened.

## Key files
- `crates/world/src/lib.rs`: `DiedAt` and `World::died_at`, taken at the bot's own `player_combat_kill`.
- `crates/plan/src/recover.rs`: the judgement (`judge`, `value`, `cost`), the gate and the trip (`Plan::recover_gate`), the state (`RecoverState`).
- `config/recover.toml`: the window, the walk, the danger and the early worth rows, each number with its source.
- `crates/plan/tests/recover.rs`: each refusal on hand-built deaths, and the trip on the server model.

## How it works
- **The record.** `ServerPlayer.die` sends `ClientboundPlayerCombatKillPacket` before `dropAllDeathLoot` (the 26.1.2 jar, probe 46884555133), so when the world steps that packet its slots still hold what is about to fall. `DiedAt` keeps the feet's position, the dimension, the world tick and the server tick, every stack held (armour and off hand), and the death message's key and killer. The respawn keeps it; the next death replaces it. The place is the bot's own position, never anything read about the world it was not sent about itself.
- **The judgement**, once a death, at the first choice after the respawn (`RecoverState::judged` holds the death's server tick). In order: a key in `[danger] refuse` (lava, inFire, outOfWorld: items in lava or fire burn, `ItemEntity.hurtServer`; drown: the body has no buoyancy, and race 46889956217 rs-l00-b08 found no path to its pickaxe under the water that drowned it); a killer in `refuse_killers` (the warden: race 46905476005's two trips back to one each died again); a place below the dimension's floor (the void); another dimension; lava memory holds within `lava_near` of the feet cell (an onFire death at a lava edge: the issue's "never by the same path into lava"); sculk memory holds within `sculk_near` (12) of it (the deep dark, where a sensor or shrieker calls the warden); the night rule (`recover::dark`): a hostile killer under the open sky at a night at the death that is not over yet, unless the bot now holds more armour than it died with; nothing worth it; worth no more than the trip's cost times `risk` (2.4: of race 46905476005's twelve trips five brought anything back, so a trip returns 5/12 of its worth); the walk plus `margin` past the window. Else taken.
- **Worth, in ticks to remake.** The rows of `config/structures.toml` (`[[worth]]`, `[[counts_as]]`, `[food]`: iron 1,380 an ingot, flint, obsidian, gold, food 375 a hunger point) and `config/recover.toml`'s rows for what takes long to remake (diamond, blaze rod, ender pearl, eye of ender; estimates, marked). Wood, stone and their tools, dirt and coal are worth nothing: the bot remakes them on its way (the director's rule, 2026-12-02, after race 46905476005's trips lost 8,248 ticks a death against 6,710 with none, chasing logs and stone). For each row the run needs before its `until` stage: what fell, less what is held again, capped at the shortfall, times the row's ticks. **Cost**: the trip's ticks, the straight line from the respawn to the place times 12 ticks a block, measured on race 46889956217's two trips (134 blocks in 1,620 ticks, 141 in about 1,740); the structures' 6 was half of it.
- **The window.** `ItemEntity.LIFETIME` is 6,000 (probe 46884555133), counted on the server's clock from the death: the least the drops last (they age only while their chunk ticks).
- **The gate.** `Plan::recover_gate` runs at each idle choice, ahead of the chest fetch and the structures' detour (drops despawn; a chest keeps); when it answers a task of its own those two gates are passed over. A defence, an escape, a swim, a meal, a portal's entry or the dragon fight chosen goes ahead.
- **The trip**, mirrored on the structures' detour: over when the window closes or the dimension changes; under the danger line or with a foe in range it waits (noted once a wait); `pack` (3, footwork's swarm count) hostile mobs seen within `pack_radius` of the place hold it the same way. Out of `scatter` (8 blocks: a death's drop is thrown at up to 0.5 blocks a tick, `LivingEntity.createItemStackToDrop`) of the place, a far walk (`Walk::far`, `Task::Explore`); when its route is not found all the way, a leg along the trail instead (the planner's own positions every 200 ticks as they stood at the death, the furthest point within `trail_leg` of the feet and nearer the place: race 46905476005's trips to cave deaths ended no nearer four times in twelve). All under the progress invariant: a walk ending no `nearer` than the best, or a search finding no way, is a strike, and `walks` strikes or `overrun` times the cost spent end it (the ticks waited under danger or a hold are not counted: the window bounds a wait; races 46889956217 rs-l00-b06 and 46905476005 rs-l01-b00 were ended by the overrun while held, the window still open). Within `scatter`, the nearest drop seen (`seen::entity_seen`) within `scatter` of the place is walked to (`Goal::Pickup`), then, if it still lies there, onto its own cell (`Goal::Block`: the pickup goal's octile range is wider than the touch box). One still lying after those two walks, or walked to past `pickup_ticks`, is given up (race 46889956217 rs-l00-b08: an unbounded retry turned the heading twelve times into a relocation). With none left in sight the trip is over.
- **The end** notes what came back, counted exactly: the drops seen near the place are known by entity id, and a `take_item_entity` naming one counts its stack (the rise in the kinds that fell is noted beside it; it counts what the bot mined meanwhile too), the ticks since the death and on the trip, and the drops walked to. Armour back sets `equip_at` to now: `equip` puts it on at once, noted `re-equip`.
- **The ledger.** `recovery taken` or `recovery refused`, each with its worth (by part), its cost, the risk and the reason, `recovery waits`, `recovery walk`, `recovery walk ended no nearer`, `recovery drop`, `recovery drop given up`, `recovery over: N of M items back`, `re-equip`. `RecoverState` counts deaths judged, taken, refused, trips with items back, and items back.

## Limits
- **With the cave rule no trip is taken in a spawn race so far.** Round 5 (74b2ef88, races 46947567011 and 46947575587, 56 bots): 32 deaths, 32 refused, 0 taken. The cave rule refused 26 (17 deep, 7 no open sky, 2 night), 19 of them worth more than cost times risk. Deaths 32 against main's 40 (bb74cd43, races 46946520734 and 46946526437), gear 33 against 33: the trips did not run, so neither number is theirs. The trip code is proven by the tests and by rounds 2 to 4 only.
- **The guarded trip replaces the cave rule** (issue 81, Dec 2 night). A death under no open sky (`DiedAt::open_sky`) or more than `deep` (16) under sea level (63) is taken as a guarded trip (`recover::guard`, noted "recovery taken, guarded"): the cave's dark still spawns mobs, so the trip's first hit by an entity since it began (`World::hits` with a cause) ends it (`recover::recover_hurt`, noted "hit by a <kind> ... on a guarded trip"), and the planner's own choice (a defence, an escape) takes over. Any trip ends at health at or under `reserve` (12, one hit's margin above the danger line 8), not a wait. Round 5's cave rule had refused 19 deaths worth more than cost times risk; these are now trips. A recovery walk cut by an always-row (a defence's retreat) is not a strike (`Plan::recover_cut`, called where a row cuts the task in hand, noted "recovery walk cut"): race 47056463014 struck out rs-l00-b06's trip on three such cuts. The held path back (`Plan::recover_back`, `recover::Back`): a guarded trip over with no pickaxe held (`recover::holds_pickaxe`) and the feet more than `back_under` (2) under its start walks back to the start before the planner goes on, under its own budget (distance times `ticks_per_block` times `overrun`) and `walks` strikes, noted "recovery way back begun" and "recovery way back over". Race 47056463014 rs-l01-b13 walked its trail to y 11 holding nothing and, the trip failed, spent 40,000 ticks stairing up to a log by hand; paired against recovery off (47079448133) the trips without it lost runs (a new stage after the first death 1 of 16 against 6 of 23). Waiting for a pickaxe instead (6ae342db) let no trip walk: the window closed first (docs/problems/recovery.md). A guarded trip back to a shooter's kill is refused (`[danger] refuse_guarded`: skeleton, stray, bogged, parched): of 17 guarded trips back to a skeleton's kill (races 47099898451, 47130059837), 7 were followed by a death within 6,000 ticks of the trip's end. The walk back is priced at 22 ticks a block (`ticks_per_block`, the median of the trips that reached their drops; none arrived from beyond 198 blocks), and a death is judged only once the respawn's health has come. The open wall: a cave death is reachable again only by digging, and a respawned bot has no tool inside the window (docs/problems/recovery.md, "The wall now").
- The race's ledger reads the trip only through these notes; the race summary does not yet count recovered runs.
- A death in the Nether or the End respawns the bot in the overworld: refused as another dimension.
- The window is counted from the death on the server's clock; drops in an unloaded chunk last longer than the trip believes.
- The cost is a straight line; the trip's end note records the real ticks, to measure it.

## See also
- [[structures]] - the detour whose trip and worth rows the recovery reuses.
- [[chests]] - the fetch after a respawn, which runs after the recovery.
- [[planner]] - the gates at each idle choice.
