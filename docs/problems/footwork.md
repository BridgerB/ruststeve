# Footwork (issue 75)

## Need
A fight with a melee mob was approach, strike, stand: the bot faced the mob in reach and struck each time its charge filled, taking the mob's blow on every trade (a zombie in reach strikes every 20 ticks, and the bot never stepped out). The shield, carried since issue 15, went up only for blazes and fireballs.

## What the jar says (probe 46833225147, config/footwork.toml)
- A mob strikes when `getAttackBoundingBox()` (its box grown by 0.828 sideways, not up) meets the player's box, its cooldown is spent and it sees the player; it swings the same tick (`animate` 0), and its next blow is 20 ticks on.
- A zombie, 0.6 wide, so reaches 1.43 blocks per axis from centre to centre; a spider 1.83; the player strikes from 3.
- A zombie walks at about half the player's back-key pace.

## Done (world terms)
- Inside a melee mob's reach with its blow due, the bot is out of it before the blow; outside it, the bot strikes as its charge fills. With no way back and a shield, the blow lands on the shield.
- An arrow in flight at the bot meets a raised shield.
- Pooled over paired races (same worlds, same seeds, main against this branch), melee blows taken per kill go down and fight deaths do not go up.

## Risks
- Backing out walks the bot away from where it was going; a mob that never stops closing turns a fight into a long retreat (the fight's own `NO_HIT_TICKS` and `FIGHT_TICKS` still end it).
- A second mob behind: the back way is checked for lava, fire, drops and walls, not for mobs.
- A spider closes nearly as fast as the back key and leaps.
- A held item with the `attack_range` component (a spear) changes a mob's reach; not modelled.

## Last recorded failure
None yet: the evidence is in the PR.
