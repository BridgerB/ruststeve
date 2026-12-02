# Critical hits (issue 74)

## The bar (main, under Bridger's delegation, 2026-11-28 5:32 PM Denver, relayed by the director)

#74's revised bar is ACCEPTED.
- Dragon line: record it as "not met, because the dragon's parts are not LivingEntity (a crit on the dragon's id lands on its body for 3.25, below the head's plain 6)". The helper stays off the dragon path. Add a unit test that it never fires on a dragon target, part or id.
- Judged on three things: the 3 parity rows (c01-crit, c01-plain, c01-sprint, real against sim); the unit tests; and damage taken per kill lower in the iron-kit race, over two 8-lane races against the previous commit. I'll budget those races when you have a green hash.
- Reported, not a gate: the blaze and wither skeleton crit count from a real Nether snapshot.

## Needs
Every strike was a standing swing. A blow struck while falling is half as much again: an iron sword's 6 becomes 9, a blaze's 20 health three blows instead of four, a zombie's 20 three instead of four. Each blow saved is a mob's turn to hit the bot.

## From the jar (probes 46205419906 and 46206137280, config/crit.toml)
- `Player.attack`: damage `ATTACK_DAMAGE x (0.2 + s x s x 0.8)` plus the item's bonus, times 1.5 when `s > 0.9` and `canCriticalAttack(target)`; the crit sends `ClientboundAnimatePacket(target, 4)`. A crit is never a sweep.
- `canCriticalAttack`: `fallDistance > 0`, not on the ground, not climbing (the feet's block in `#climbable`), not in water, not blind (`isMobilityRestricted`), not riding, the target a `LivingEntity`, not sprinting.
- The server's fall comes from our moves: a move down adds to it, a move that lands or a move up resets it. The bot sends a tick's attack before that tick's move, so the server judges the attack on the last move sent: the body as it stands when the strike is chosen.
- **Dragon strikes: not met, because the dragon's parts are not LivingEntity (a crit on the dragon's id lands on its body for 3.25, below the head's plain 6).** The attack's target is `ServerLevel.getEntityOrPart(id)`, and `EnderDragonPart extends Entity`; the dragon's own id is a `Mob`, but `EnderDragon.hurtServer` hands the blow to its body part, a quarter and one (9 / 4 + 1 with an iron sword). The helper refuses the dragon, part or id (`Plain::Dragon`), and the model's `strike_dragon` has no multiplier.
- The zombie's armour is 2 (`Zombie.createAttributes`): a plain iron blow on it is 5.9, a crit 8.86.

## The helper (`plan::strike::when`)
Pure. In: the world, the body, the target's box and kind, the swing's charge (ticks until a full one), the danger line, the blow boxes, the reach. Out: `Jump`, `Hit(Crit)`, `Hit(Plain(reason))` or `Wait(why)`.
- The arc is the physics' own `step` with jump pressed, so a ceiling cuts it where the real one would.
- It jumps on the ground when the arc's first tick that falls with the target in reach comes no earlier than the swing is charged (7 ticks on open ground): the blow loses no time to the jump.
- It refuses the jump, and strikes plain when charged, for: the dragon, a target that is not living (a crystal), a creeper (never fought, `never_jump_at`), at or under the danger line, two hostile mobs or more in reach (`crowd`), a melee foe whose next blow could land before the body does or whose swing has not been seen yet (`FoeNext`, `foe_attack_every` 20: "strike plain: foe's attack due"), blind, in water, climbing, sprinting, a rise under `min_rise` (a 2-high ceiling), a blow box the arc would rise into, a fall beside the feet (`defend::edge`), or no falling tick in reach.
- Each blow's ledger line: `strike crit` or `strike plain: <reason>` (`Strike::note`).

## Done in world terms
The c01 rows: the same zombie dies to three blows on the fall and lives through three standing or three sprinting, on the real server and in the model alike. In the iron-kit race, the health a kill costs goes down.

## Risks
- A fight that moves: the arc is predicted with no input pressed; a caller walking while it jumps lands elsewhere. The callers pass their own reach, and the strike goes only on a tick that falls in reach now.
- The model applies no armour to mobs (a zombie's 2): its blows run 1.6% over the real ones. The c01 rows' margins (17.7 or 18 against 20; 26.6 or 27 against 20) hold either way.

## Walls


## The callers
- `plan::defend`'s Fight stance: every blow by the helper (a shooter's only with `shooter_crit`, replacing its `CRIT_LEAD` jump), the foe's swings read each tick (its arm swing, a hit by its kind) into `foe_swing_at`; each blow notes `strike crit on <kind> <id>` or `strike plain: <reason> on <kind> <id>`; the closing note's "swings falling" counts the crits.
- Not wired: the hunt's swing (its task has no notes to write the blow's line to), the retreat's strike and the strike in passing (a retreat never jumps), the dragon (never crits).
### 1. Jumping from the edge of reach loses the first blow (CI 46208353755, trace probe 46209849017)
- **What happened**: with every charged swing a jump (91c8542e), `bot::nether_fight::a_fight_on_an_open_bridge_never_ends_in_lava` died to a wither skeleton: 2 swings, 1 landed, no kill.
- **First hypothesis, refuted**: that the rise lifted the eye out of defend's eye-to-middle reach gate. The trace (the same fight at 91c8542e, one line a tick: scratch branch wip-74-trace, never evidence) shows the gate held on every tick of each rise (2.84 down to 2.41).
- **Read from the trace**: the bot jumped as soon as the foe's middle came within 3 (2.99 at tick 24, 2.72 at 46, 2.82 at 67). In the 7 ticks to the fall the skeleton closed and hit the bot in the air each time (20 to 14.9 at 31, 16.4 to 11.3 at 52, 12.1 to 7.0 at 73), and an airborne body takes the knock whole: out to 4.2 from the foe, then a walk back in. The third hit put it under the danger line before its swing; the retreat from a wither skeleton (as fast as the bot) does not get away, and it died at tick 246.
- **Fix** (a9b70878, f49efcc8): `strike::when` takes no jump whose rise carries the target out of the caller's reach (`Plain::LeavesReach`; defend passes its own measure, a melee foe's middle): from the edge of reach the bot strikes first, plain. No jump with lava, a void or a harmful drop within the knock's 3 blocks (`Plain::Edge`). A charged swing that waited twice `CRIT_WAIT` is struck plain (`Plain::Waited`).
- **Judged**: probe 46209480918 on a9b70878, 53 of 53 (the bridge fights, blaze_fight, defend, shield, plan strike and spawner).

### 2. A crit jump with creepers in flee range (race 46214395151)
- **What happened**: creeper deaths numbered 7 on fbc2f246 against 1 on main in the iron-kit pair. Three were read from their ledgers (ticks are the ledger's server ticks, 20 apart):
  - **rs-l05-b07**: creeper#87 was first seen at 2780 and seen at 16 at 10320. The bot was in a retreat, flipping between pressing foes (defend's existing switch); the fuse came at 2 at 10460 and the bot died at 10480. No #74 path fired in its last 600 ticks.
  - **rs-l01-b05**: creeper#801 was first seen at 8000 and at 15 at 8260. The never-fight retreat began at 9640 with it at 8; it was 5.9 away at 9840 ("away steps, never struck"), the fuse came at 3 at 9920, and the bot died at 9960. No #74 path fired in its last 600 ticks.
  - **rs-l02-b03**: creeper#1469 was first seen at 4480. The never-fight retreat from creeper#1929 began at 7760, and at 7780 defend's existing pressing switch turned it to Zombie 1648, with the creepers at 7 and 8. Then came `7800 note strike crit on Zombie 1648`, so a crit jump was taken between 7780 and 7800 with both creepers within the retreat's flee radius 8, followed by `7820 note strike plain: foe's attack due`, `7840 note strike plain: foes in reach` with `7840 creeper#1469 fuse at 3`, and `7860 note strike plain: ceiling` before the bot died at 7860. The helper held no strike back, and the retreat had already been dropped by the pressing switch before any #74 note. But it did jump with creepers in flee range.
- **Fix**: any `never_jump_at` kind (the creeper) within `never_jump_within` 8 of the feet cancels the crit and its wait at once: no jump from the ground, and no wait in the air for the fall (`Plain::CreeperNear`, "strike plain: creeper near"). Test: `a_creeper_near_cancels_the_crit_and_its_wait`.
- **Not settled**: the other four creeper deaths were not read, and the count is one race pair. The never-fight retreats that never struck are #70's ground (rs-l01-b05, rs-l04-b04, rs-l06-b03, rs-l06-b13).

## Judged
- **Parity** (parity 46213102251 on c73ec0bf): c01-crit, c01-plain and c01-sprint match real against sim, 3 of 3. The crit kills the zombie (kills 1 real, 1 sim); plain and sprint blows leave it alive (0, 0).
- **Iron-kit pair**: race 46214395151 (fbc2f246) against race 46214397135 (main 3cc8fc5b). Both used spawn start, goal iron-kit, seeds typecraft and cold, 8 lanes x 14 bots, cap 36000. Mob damage taken per kill was 12.85 against 18.64 (604.0 over 47 kills, against 708.4 over 38). The counts are by a script reading the ledgers: a kill is a mob gone within 60 ticks of a blow landed on it.
- **Firings**: 63 `strike crit` and 132 `strike plain`. The plain reasons were foe's attack due 63, foes in reach 34, ceiling 20, edge 11, no fall in reach 3, in water 1.
- **Deaths**: 31 against 35, with skeleton arrows 14 against 30. Creeper deaths were 7 against 1; their ledgers show retreats that never struck, or defend's existing switch to a pressing zombie, and no crit jump. More bots alive longer is a hypothesis, not yet confirmed.
