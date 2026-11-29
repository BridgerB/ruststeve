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
- It refuses the jump, and strikes plain when charged, for: the dragon, a target that is not living (a crystal), a creeper (never fought, `never_jump_at`), at or under the danger line, two hostile mobs or more in reach (`crowd`), blind, in water, climbing, sprinting, a rise under `min_rise` (a 2-high ceiling), a blow box the arc would rise into, a fall beside the feet (`defend::edge`), or no falling tick in reach.
- Each blow's ledger line: `strike crit` or `strike plain: <reason>` (`Strike::note`).

## Done in world terms
The c01 rows: the same zombie dies to three blows on the fall and lives through three standing or three sprinting, on the real server and in the model alike. In the iron-kit race, the health a kill costs goes down.

## Risks
- A fight that moves: the arc is predicted with no input pressed; a caller walking while it jumps lands elsewhere. The callers pass their own reach, and the strike goes only on a tick that falls in reach now.
- The model applies no armour to mobs (a zombie's 2): its blows run 1.6% over the real ones. The c01 rows' margins (17.7 or 18 against 20; 26.6 or 27 against 20) hold either way.

## Walls
(none yet)

## The callers
- `plan::defend`'s Fight stance: every blow by the helper (a shooter's only with `shooter_crit`, replacing its `CRIT_LEAD` jump); each blow notes `strike crit on <kind> <id>` or `strike plain: <reason> on <kind> <id>`; the closing note's "swings falling" counts the crits.
- Not wired: the hunt's swing (its task has no notes to write the blow's line to), the retreat's strike and the strike in passing (a retreat never jumps), the dragon (never crits).
