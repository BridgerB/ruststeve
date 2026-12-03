# Footwork (issue 75)

## Need
A fight with a melee mob was approach, strike, stand: the bot faced the mob in reach and struck each time its charge filled, taking the mob's blow on every trade (a zombie in reach strikes every 20 ticks, and the bot never stepped out). The shield, carried since issue 15, went up only for blazes and fireballs.

## What the jar says (probe 46833225147, config/footwork.toml)
- A mob strikes when `getAttackBoundingBox()` (its box grown by 0.828 sideways, not up) meets the player's box, its cooldown is spent and it sees the player; it swings the same tick (`animate` 0), and its next blow is 20 ticks on.
- A zombie, 0.6 wide, so reaches 1.43 blocks per axis from centre to centre; a spider 1.83; the player strikes from 3.
- A zombie walks at about half the player's back-key pace.

## The swarm (race 46855683980, #76 typecraft rs-l00-b00, tick 13,800)
Five spiders at night round the bot at its crafting table. The defend began as a Fight on one spider, turned to a retreat at 14,000 (its sprint refused by a wall), then switched foe between two spiders 24 times; each switch rebuilt the stance with `stance_for`, a Fight above the danger line. Health went from 20 to 0.2 in 900 ticks, then death. A spider runs faster than the bot walks and climbs any wall or pillar: no route away answers five of them.
- 3 or more melee foes within 6 make the stance a Retreat, wherever it is decided.
- Under the danger line or in a swarm, with a melee foe within 3, the bot digs a shaft one wide and three deep under its feet, seals it with a held block over its head, and eats there when hungry. Each dig is checked on seen cells (no lava or water seen beside or under, no drop seen under); a dig that is not safe turns to a pillar of held blocks two high, and so does any shaft whose floor would reach the overworld's lava-lake level (y -54), where unseen lava is common.

## Where the footwork-era blows came from (issue 75b, blows probe 46975449462)
182 bots on main after #108 (races r2 to r5 of #81, seeds typecraft, cold and pale-garden, cap 72,000, revive) took 185 melee blows. The `replay blows` binary printed the ticks before each blow; three shapes covered most of the fight blows:
- **The step.** The foe stood a block under the bot (or on a ledge over it), so its box did not overlap the bot's in height and `footwork::choose` gave no answer; the bot held, and the foe stepped up and struck a few ticks later. A mob climbs a one-block step (1.25 at the top of its jump) and drops three blocks unhurt, so a foe within `climb` under or `drop` over is answered as level (`footwork: ... , off its level`).
- **The close-in.** Out of the bot's reach (3) but within `let_come` 1.5 of its own, the fight walked at the foe, ran its gap down to nothing, and took the blow before its own charge was ready. Now the bot holds (or backs out) and lets it come for up to 40 ticks (`footwork: let <kind> <id> come`), then closes in on a foe that does not.
- **Two foes.** Backing out of foe A walked into foe B already in contact; the fight's pressing switch waits for A to leave the radius. A turn to the foe in contact was tried (9706e0d8) and taken out: see the paired race below.

## The paired race (pale-garden, 1 lane x 14 bots, cap 72,000, revive; v2 1aaa5e34 47024662555 against main a1a0dca2 47024666104)
Per bot, the two arms met very different fights: v2's bots met a pack of zombies near spawn on the first night (5 bots, ticks 6,000 to 9,000), main's met none there. Blows per kill (56/51 against 28/45) mostly measures that exposure. Per melee fight (`fights.ts`: a defend whose foe is a melee kind, by the number of melee foes it named), pooling the pale-garden lanes with the fixes (v2 and 9706e0d8) against main (this race and #81's r2, r4, r5 lane 2):

| arm | lone-foe fights | blows | per fight | melee deaths | 2+ foe fights | blows | per fight | melee deaths |
|---|---|---|---|---|---|---|---|---|
| main | 55 | 41 | 0.75 | 4 | 18 | 26 | 1.44 | 0 |
| fixes | 39 | 8 | 0.21 | 1 | 14 | 48 | 3.43 | 6 |

The fixes answer a lone foe; in a crowd they did worse. Letting one zombie come let the others strike, and each turn to a foe in contact restarted the fight on it. So let-come now asks for a lone foe (no other melee mob within the swarm radius 6; `footwork: a crowd of N melee foes ..., not let come`, once a fight), and the turn is gone; a crowd gets main's fight.
- A first guess, that the dig-in started with a foe already in reach and cost the blows, was selection: the dig-in fires in the worst fights. Off (1f86d9d7), pale-garden took 32 blows for 26 kills and 4 melee deaths in 14 bots against main's 49 for 124 and 4 in 42, so it stays on.

## Issue 75c: where the fights are (Dec 3)
The switch: `config/footwork.toml` `enabled` (default true). False and a melee fight's feet are not chosen (no let-come, back, circle, guard or stand); the swarm's retreat and the dig-in stay in both arms. The control arm is ref `race-75c-off`, the same tree with `enabled = false`.

- **Iron-kit, cap 36,000, from spawn, 1 lane x 14 on each of cold, jungle and badlands, on (42512cfc, race 47107563576):** bots stop at the goal, mostly before the first night: 809k ticks in all, 5 kills, 7 melee blows, no deaths. Footwork fired (7 let-come, 4 back, 4 circle, 8 stand). Too few fights to judge, so the pair is repeated with `hold=true` (each bot lives to the cap, through the night).
- **v3 (2be4ed4a) against main (#108) on 72k revive races** (`compare2.ts`: damage is each melee hit's health drop): cold, v3 47044658229 (28 bots) 22 blows, 0.46 damage a kill, 1.40 blows per 100k ticks, 5 melee deaths; main 47044661750 (14 bots) 23 blows, 1.16, 2.98, 3. Pale-garden v3 47034123683 (28): 23 blows, 0.62 a kill, 1.40 per 100k, 4 melee deaths.
- **Which move each blow followed** (`before.ts`, v3 and the on arm, 52 blows): no footwork note in the 40 ticks before 34 (retreats, dig-ins and the tick after a defend ends), stand with the blow due 8, stand off its level 3, circle 4, let-come 2, back out 1. Stand is footwork's own largest source: no open way back and no shield.
- **Wall: no level way back (race 47107563576 rs-l01-b02, tick 4,480):** a bot that cut stairs down to iron met a zombie on the stairs. The way back was up a stair, and `open_way` asks for the feet cell open, so every back was shut. It stood inside reach with the blow due in 8 and took three blows (20 to 10.3). Fix (15c119e8): `footwork::step_up_way`, a full block ahead with air over it and over the head, is tried after the level backs. The back then jumps (`Footing.climb`) and notes `footwork: back up a step`. Test `no_level_way_back_climbs_a_step`.

- **Read the final ledgers.** A race's `evidence-lane-N` assets are the last 5-minute upload, cut short; the `batches-<run>` asset holds the final ledgers. Numbers here are from the batches.
- **Iron-kit pair 1 (no hold, 42 bots an arm, cold, jungle and badlands):** on 42512cfc (47107563576): 15 melee blows, 43.9 damage, 8 kills, **5.49 damage a kill**, 3 melee deaths, 1.71 blows per 100k ticks; footwork fired 17 let-come, 15 back, 23 circle, 11 stand. Off a4640548 (47116118840): 33 blows, 96.3 damage, 10 kills, **9.63 a kill**, 6 melee deaths, 4.42 per 100k; no footwork note (the switch switches). The gap is mostly cold, where off met four fights with 3 or more foes (16 blows) and on none. The on arm's 3 melee deaths were in retreats under the danger line (rs-l00-b07: a creeper and a zombie took the defend in turn at 3 health), not in footwork's fights. Funnel: iron-kit 25 of 42 on, 21 of 42 off.
- **Fortress pair (snapshot race-46868574843 lane 0, far-fortress, goal race, cap 24,000, 14 bots an arm; on e4b52030 47126571691, off ecb21cda 47126578941):** no melee fights in either (blows 0 and 1; every death a blaze's). The spawner: on 5 of 14, off 12 of 14. That gap is not footwork. 10 on bots looped `explore to X failed: NoPath (turn the heading a quarter)` 250 to 365 times each, from ticks 320 to 3,720 to the cap, with no defend and no footwork note in the run; the off arm had no NoPath. The 14 bots of a lane share one server, so a lane is one world draw. Flagged to the fortress search's owner; the pair is run again.
- **Iron-kit pair 2 (`hold=true`, every bot to the cap through the night; 42 bots an arm):** on e4b52030 (47134576142): 6 blows, 17.3 damage, 17 kills, **1.02 damage a kill**, 0 melee deaths, 0.52 blows per 100k ticks; footwork fired 39 let-come, 41 back, 38 circle, 0 stand, and the step-up back 2 times (`footwork: back up a step`). Off ecb21cda (47144137565): 13 blows, 57.0 damage, 11 kills, **5.18 a kill**, 3 melee deaths (zombie, cave spider, a husk's spear), 1.17 per 100k. Funnel: iron-kit 22 of 42 on, 20 of 42 off.
- **Pooled, the two iron-kit pairs (84 bots an arm):** on 21 blows, 61.2 damage, 25 kills: **2.45 damage a kill, 3 melee deaths**. Off 46 blows, 153.3 damage, 21 kills: **7.30 a kill, 9 melee deaths**. Iron-kit reached by 47 of 84 on and 41 of 84 off.
- **Arrow deaths** (16 on, 12 off over the two pairs): 15 of the 16 on had no footwork move in the 200 ticks before (`arrowctx.ts`); footwork answers no shooter. The on arm's cold lane of pair 2 drew a skeleton-heavy night: an idle bot met 117 skeleton defends.
- **Far-fortress, run again on main bdb9fa56 with 75c (a430f7cf; on 47153611747, off 47153616732):** 0 of 14 reached the spawner in either arm. 10 and 14 bots looped `explore to X failed: NoPath` from about tick 700, and there were no defends at all. From this snapshot the fortress stage is blocked on main, whatever footwork does (raised with the director). The fortress pair is taken from the `typecraft` fortress snapshot instead (race-44678197603 lane 0, from before gen-xray, so its memory carries X-ray: marked).
- **Typecraft fortress (race-44678197603 lane 0, from before gen-xray; on 47161747170, off 47161753141, a430f7cf):** 0 of 14 reached the spawner in either arm. No melee blow was taken; the defends were 5 and 2 (skeleton, piglin).
- **At the spawner (far-fortress frontier, race-46140744043 lane 3, Nov 28; on 47169488451, off 47169495328, a430f7cf):** every defend was a blaze's (72 and 116), and no melee mob struck. Footwork answers no shooter and fired 0 times. All-cause damage per kill was 1.02 on (69.6 for 68 kills, 0 deaths) against 0.71 off (78.4 for 110, 1 fireball death). The blaze fight's code is the same in both arms, so that difference is the fight's own variance. **Across the three fortress snapshots there is no melee fight for footwork to answer.** The issue's "from the fortress snapshot" clause is put to the director on the issue.

## Issue 75d: the blaze fight (Dec 3)
The director kept the fortress clause (issue #75, Dec 3): the design puts footwork in the blaze and wither skeleton fights, so 0 firings at the fortress was missing scope, and damage a kill at the spawner was worse on (1.02 against 0.71).

- **No shield at the spawner.** The spawner pair's 28 bots hold no shield: the Nether shield is made only "on safe ground", and beside an awake spawner there is none (`shield waits for safe ground`, 14 and 15 notes). Every fireball was judged with the shield down (64 on, 133 off). So the issue's "shield raised for a fireball in flight" cannot fire there, and the feet are what is left.
- **Where the blaze damage lands** (`hittask.ts`, the spawner pair, both arms): fireballs 35 hits for 101.5 of 148.0 damage, a blaze's touch 6 for 21.6, and 28 of the 35 fireball hits came with **no task running**: a fight on a blaze ends at its kill, then the bot stood still beside the spawner (no task, or the planner's retry wait) while the other blazes charged and fired (rs-l00-b02 off: idle from tick 3,640 to 3,940 with blazes 267 and 268 charging at 4 blocks, hit at 3,840).
- **A wither skeleton** is a melee kind in `[[kinds]]` (0.7 wide), so footwork answers it in any fight already; none struck a bot at any fortress snapshot (one blow in 84 bots). Test `a_wither_skeletons_blow_due_is_backed_out`.
- **Tried and reverted (8690bce6): the weave.** A blaze aims each fireball at where the bot stands when it fires, so `footwork::weave` stepped across a charged blaze's line (side keys, facing it, kept on the deck), in the blaze fight and while no task ran. Spawner pair on the far-fortress frontier (race-47065124190 spawner snapshot, 14 bots an arm, cap 24,000; on 4be422f9 47187469998, off f7ffcdf9 47187476574): it fired 204 times in fights (1,334 ticks) and 369 idle, but fireball hits were 22 on against 19 off (18 and 9 with no task), kills fell from 257 to 151 (median a bot about 10 against 24), and damage a kill rose from 0.42 to 0.77 (mobs alone 0.26 to 0.52). At 3 or 4 blocks a fireball arrives in a few ticks, too soon for a side step to clear it, and a bot crossing the deck strikes less. Reverted. Also seen: "player_attack by player" (one bot's sweep on another, 14 bots on one deck) is 38 to 42 of the damage in each arm, a lane artifact. From the fortress snapshot (race-46868574843 lane 0, 47187866198, on only) 6 of 14 reached the deck: the NoPath loop is gone with main 7ae89c62 merged.

## Done (world terms)
- Inside a melee mob's reach with its blow due, the bot is out of it before the blow; outside it, the bot strikes as its charge fills. With no way back and a shield, the blow lands on the shield.
- An arrow in flight at the bot meets a raised shield.
- With a blaze's volley coming, the bot is moving across its line, in the fight and out of it.
- Pooled over paired races (same worlds, same seeds, main against this branch), melee blows taken per kill go down and fight deaths do not go up.

## Risks
- Backing out walks the bot away from where it was going; a mob that never stops closing turns a fight into a long retreat (the fight's own `NO_HIT_TICKS` and `FIGHT_TICKS` still end it).
- A second mob behind: the back way is checked for lava, fire, drops and walls, not for mobs.
- A spider closes nearly as fast as the back key and leaps.
- A held item with the `attack_range` component (a spear) changes a mob's reach; not modelled.
- The weave walks the bot about a deck under blazes: `open_way` keeps lava, fire and drops out of its steps, but a step can take it into a second blaze's touch.

## Last recorded failure
The fortress clause of the done condition: three fortress snapshots (far-fortress fortress and spawner, typecraft fortress) produced no melee fight in 84 bots, so footwork never fired there. Far-fortress from its fortress snapshot is also blocked on main by an explore NoPath loop. The bar is put to the director on issue #75.
